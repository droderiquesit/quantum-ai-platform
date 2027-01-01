"""Ownership, publication and retirement, on a real bare repository."""

import pathlib
import subprocess
import unittest

from engctl import intake, scheduler
from engctl.core import ROOT, Blocked, Denied, Invalid
from engctl.git import Git
from tests.support import A, Lab, part, toy, write


class Merged(Lab):
    def setUp(self):
        super().setUp()
        self.start(self.objective(toy()))
        self.engine().run()
        self.row = self.store.one("select * from registry")
        self.ref, self.pr = self.row["ref"], self.row["pr"]
        self.branches = self.engine().branches

    def merge(self):
        self.github.squash(self.pr)
        self.engine().run()

    def clean(self, apply=True):
        return self.branches.cleanup(self.github, apply)

    def assert_kept(self, reason, **row):
        for k, v in row.items():
            with self.store.tx() as db:
                db.execute(f"update registry set {k}=?", (v,))
        before = self.remote_refs()
        r = self.clean()
        self.assertEqual(self.remote_refs(), before)
        self.assertEqual(r["counts"]["removed"], 0)
        self.assertIn(reason, " ".join(r["items"][0]["reasons"]) + r["items"][0]["outcome"])


class Cleanup(Merged):
    def test_a_squash_merged_branch_is_removed_and_nothing_else_moves(self):
        person = self.clone("person")
        person.run("push", "-q", "origin", "main:refs/heads/ai/feat/looks-like-ours", "main:refs/heads/feature/x")
        self.merge()
        self.assertEqual(self.store.control("cleanup"), "owned-merged-only")
        others = {r: v for r, v in self.remote_refs().items() if r != self.ref}
        # A squash leaves the branch's commits off main; that is not a reason
        # to keep it, and ancestry is not the reason to remove it.
        self.assertFalse(self.git.is_ancestor(self.row["expected_oid"], self.git.remote_oid("origin", "refs/heads/main")))
        r = self.clean()
        self.assertEqual((r["counts"]["removed"], r["mode"]), (1, "live"), r)
        self.assertEqual(self.remote_refs(), others)
        self.assertFalse(pathlib.Path(self.row["worktree"]).exists())
        self.assertIsNone(self.git.local_oid(self.ref))
        # The same event again: a no-op, and the name stays retired.
        again = self.clean()
        self.assertEqual((again["items"], self.remote_refs()), ([], others))
        self.assertEqual(self.store.one("select state from registry")["state"], "retired")
        # The reviewed work can be put back.
        name = self.branches.recover(self.row["reviewed_oid"], "u1")
        self.assertEqual(self.git.out("rev-parse", f"{name}^{{tree}}"), self.git.out("rev-parse", f"{self.row['reviewed_oid']}^{{tree}}"))

    def test_preview_and_disabled_remove_nothing(self):
        self.merge()
        for mode in ("preview", "disabled"):
            self.store.set_control("cleanup", mode, "t")
            before = self.remote_refs()
            r = self.clean()
            self.assertEqual((r["mode"], r["counts"]["removed"], r["items"][0]["outcome"]), ("preview", 0, "would remove"))
            self.assertEqual(self.remote_refs(), before)

    def test_a_branch_that_moves_at_the_last_moment_is_kept(self):
        self.merge()
        real, new = self.branches.git.remote_oid, {}

        def racing(remote, ref):
            oid = real(remote, ref)
            # The push lands after the last read and before the delete.
            if ref == self.ref and not new:
                racing.reads += 1
                if racing.reads == 3:
                    person = self.clone("person")
                    person.run("checkout", "-q", self.ref.removeprefix("refs/heads/"))
                    write(person.path, f"{A}/late.txt", "late")
                    person.run("add", "-A")
                    person.run("commit", "-qm", "late")
                    person.run("push", "-q", "origin", "HEAD")
                    new["oid"] = person.out("rev-parse", "HEAD")
            return oid

        racing.reads = 0
        self.branches.git.remote_oid = racing
        r = self.clean()
        self.branches.git.remote_oid = real
        self.assertTrue(new, "premise: the race happened")
        self.assertEqual(r["items"][0]["outcome"], "RETAINED_NEW_HEAD")
        self.assertEqual(self.remote_refs()[self.ref], new["oid"])

    def test_a_deletion_interrupted_before_and_after_the_remote_step(self):
        self.merge()
        real = self.branches.git.delete_remote
        self.branches.git.delete_remote = lambda *a: (_ for _ in ()).throw(KeyboardInterrupt())
        with self.assertRaises(KeyboardInterrupt):
            self.clean()
        self.assertIn(self.ref, self.remote_refs())
        self.assertEqual(self.store.one("select state from registry")["state"], "active")

        def then_die(*a):
            real(*a)
            raise KeyboardInterrupt

        self.branches.git.delete_remote = then_die
        with self.assertRaises(KeyboardInterrupt):
            self.clean()
        self.assertNotIn(self.ref, self.remote_refs())
        self.branches.git.delete_remote = real
        r = self.clean()
        self.assertEqual((r["counts"]["already_absent"], self.store.one("select state from registry")["state"]), (1, "retired"))

    def test_every_doubt_keeps_the_branch(self):
        self.assert_kept("not merged")
        self.merge()
        merged = dict(self.github.pulls[self.pr])
        for reason, change in (("another branch", {"head_ref": "ai/other"}), ("crosses repositories", {"head_repo_id": 5}), ("not refs/heads/main", {"base_ref": "release"}),
                               ("not the reviewed commit", {"head_oid": "a" * 40}), ("could not be confirmed", {"merge_commit": "b" * 40}), ("could not be confirmed", {"merge_commit": None})):
            with self.subTest(reason):
                self.github.pulls[self.pr] = {**merged, **change}
                self.assert_kept(reason)
        self.github.pulls[self.pr] = merged
        branch = self.ref.removeprefix("refs/heads/")
        self.github.protected.add(branch)
        self.assert_kept("protected")
        self.github.protected.clear()
        self.github.pulls[7] = {"number": 7, "state": "open", "base_ref": branch, "head_ref": "x", "head_oid": "c" * 40}
        self.assert_kept("base of open pull request #7")
        del self.github.pulls[7]
        self.github.down = True
        self.assert_kept("502")
        self.github.down = False
        for reason, row in (("held", {"hold": "owner"}), ("another repository", {"hold": None, "repository_id": 5}),
                            ("no recovery record", {"repository_id": self.policy.repository["id"], "recovery": None})):
            with self.subTest(reason):
                self.assert_kept(reason, **row)

    def test_eligibility_itself_names_a_foreign_ref_and_a_moved_remote(self):
        """The delete has its own lease and namespace check. This is the layer
        before it, so a preview already tells the truth."""
        self.merge()
        row = dict(self.store.one("select * from registry"))
        self.assertEqual(self.branches.eligibility(row, self.github)["reasons"], [])
        self.assertIn("outside the automation namespace", self.branches.eligibility({**row, "ref": "refs/heads/feature/x"}, self.github)["reasons"])
        person = self.clone("person")
        person.run("checkout", "-q", self.ref.removeprefix("refs/heads/"))
        write(person.path, f"{A}/later.txt", "later")
        person.run("add", "-A")
        person.run("commit", "-qm", "later")
        person.run("push", "-q", "origin", "HEAD")
        self.assertIn("RETAINED_NEW_HEAD: the remote moved after review", self.branches.eligibility(row, self.github)["reasons"])

    def test_a_dirty_or_unknown_worktree_stays_while_the_merged_branch_goes(self):
        self.merge()
        write(self.row["worktree"], f"{A}/unsaved.txt", "mine")
        r = self.clean()
        self.assertEqual(r["counts"]["removed"], 1)
        self.assertTrue((pathlib.Path(self.row["worktree"]) / A / "unsaved.txt").exists())
        self.assertIn("uncommitted", self.store.one("select outcome from cleanup_log where step='local'")["outcome"])

    def test_a_worktree_in_use_or_holding_ignored_data_stays(self):
        path = pathlib.Path(self.row["worktree"])
        with (path / "README.md").open():
            self.assertIn("process is using it", self.branches.remove_worktree(str(path), self.row["host"]))
        exclude = pathlib.Path(self.git.out("rev-parse", "--path-format=absolute", "--git-common-dir")) / "info/exclude"
        exclude.write_text("*.secret\ntarget/\n")
        write(path, "keep.secret", "data")
        self.assertIn("ignored data keep.secret", self.branches.remove_worktree(str(path), self.row["host"]))
        (path / "keep.secret").unlink()
        write(path, "backend/target/debug/x", "build output")
        self.assertEqual(self.branches.remove_worktree(str(path), "another-host"), "retained: on another host")
        self.assertIn("not a direct child", self.branches.remove_worktree(str(self.git.path), self.row["host"]))
        # Build output can be made again, so it does not hold a worktree back.
        self.assertEqual(self.branches.remove_worktree(str(path), self.row["host"]), "removed")


class Publishing(Merged):
    def push_elsewhere(self):
        person = self.clone("person")
        person.run("checkout", "-q", self.ref.removeprefix("refs/heads/"))
        write(person.path, f"{A}/person.txt", "p")
        person.run("add", "-A")
        person.run("commit", "-qm", "person")
        person.run("push", "-q", "origin", "HEAD")
        return person.out("rev-parse", "HEAD")

    def test_a_persons_commit_on_our_branch_is_never_overwritten(self):
        theirs = self.push_elsewhere()
        self.github.check_results[theirs] = {"algorik-verify": "success"}
        self.engine().run()
        u = self.unit("u1")
        self.assertEqual(u["state"], "Blocked")
        self.assertIn("nobody reviewed", u["blocker"])
        self.assertEqual(self.remote_refs()[self.ref], theirs)
        with self.assertRaises(Denied):
            self.git.publish_update("origin", self.ref, self.row["expected_oid"], self.git.fetch("origin", "refs/heads/main"))
        self.assertEqual(self.remote_refs()[self.ref], theirs)

    def test_deletion_outside_the_namespace_is_refused_by_the_last_function(self):
        main = self.git.remote_oid("origin", "refs/heads/main")
        for ref in ("refs/heads/main", "refs/heads/aiX/x", "refs/tags/v1", "refs/heads/ai/*"):
            with self.assertRaises(Denied):
                self.git.delete_remote("origin", ref, main)

    def test_a_different_remote_is_refused(self):
        self.git.verify_remote("origin", str(self.bare), [])
        self.git.run("remote", "set-url", "--push", "origin", "/elsewhere.git")
        with self.assertRaises(Denied):
            self.git.verify_remote("origin", str(self.bare), [])
        plain = Git(self.git.path)
        plain.run("remote", "set-url", "--push", "origin", "https://x-token:abc@github.com/Owner/Repo.git")
        plain.run("remote", "set-url", "origin", "git@github.com:owner/repo")
        plain.verify_remote("origin", "owner/repo", ["github.com"])
        for url in ("https://github.com.evil.example/owner/repo", "https://github.com/owner/repo-2", "https://evil.example/github.com/owner/repo"):
            plain.run("remote", "set-url", "origin", url)
            with self.assertRaises(Denied, msg=url):
                plain.verify_remote("origin", "owner/repo", ["github.com"])


class Creation(Lab):
    def test_an_existing_unregistered_branch_is_left_alone(self):
        self.start(self.objective(toy()))
        from engctl.branches import branch_name
        name = branch_name(self.unit("u1"))
        self.clone("person").run("push", "-q", "origin", f"main:refs/heads/{name}")
        before = self.remote_refs()
        self.engine().run()
        self.assertEqual(self.unit("u1")["state"], "Blocked")
        self.assertEqual(self.remote_refs(), before)

    def test_the_second_publication_of_a_new_ref_loses(self):
        ref, main = "refs/heads/ai/feat/x-1", self.git.fetch("origin", "refs/heads/main")
        self.git.publish_new("origin", ref, main)
        tree = self.git.out("rev-parse", f"{main}^{{tree}}")
        other = self.git.out("commit-tree", tree, "-p", main, "-m", "other")
        with self.assertRaises(Exception):
            self.git.publish_new("origin", ref, other)
        self.assertEqual(self.remote_refs()[ref], main)

    def test_hostile_names_and_scopes(self):
        for name in ("-x", "a b", "a..b", "a.lock", "a~1", "a\nb", "@{-1}"):
            with self.assertRaises(Invalid, msg=name):
                self.git.check_ref(name)
        from engctl.core import norm_scope
        for scope in ("../x", "/etc", "a/../../b", ".git/hooks", "**", "", "a\\b", "~/x"):
            with self.assertRaises(Invalid, msg=scope):
                norm_scope(scope)
        o = self.objective(toy("u9", title="$(touch /tmp/pwned); `id` ../../x"))
        self.assertTrue(o)
        self.assertRegex(self.unit("u9")["slug"], r"^[a-z0-9-]+$")

    def test_hooks_in_the_shared_repository_do_not_run(self):
        hooks = pathlib.Path(self.git.out("rev-parse", "--path-format=absolute", "--git-common-dir")) / "hooks"
        flag = self.dir / "hook-ran"
        for name in ("pre-commit", "post-checkout", "pre-push", "reference-transaction", "post-commit"):
            (hooks / name).write_text(f"#!/bin/sh\ntouch {flag}\n")
            (hooks / name).chmod(0o755)
        self.start(self.objective(toy()))
        self.engine().run()
        self.assertEqual(self.unit("u1")["state"], "Validation")
        self.assertFalse(flag.exists())
        subprocess.run(["git", "-C", str(self.git.path), "commit", "--allow-empty", "-qm", "x"], env={"PATH": "/usr/bin:/bin", "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"})
        self.assertTrue(flag.exists(), "premise: the hooks do run for plain git")

    def test_a_restart_on_a_fresh_clone_resumes_the_published_branch(self):
        self.start(self.objective(toy()))
        self.engine().run()
        head = self.unit("u1")["head_oid"]
        self.github.check_results[head] = {"algorik-verify": "failure"}
        import os
        from unittest import mock
        self.worker.on("one", lambda p, r, c: write(r, f"{A}/again.txt", "2"))
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "second-runner"}):
            self.engine(git=self.clone("runner2"), root=self.dir / "wt2").run()
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation", u["blocker"])
        self.assertTrue(self.git.is_ancestor(head, self.git.fetch("origin", self.store.one("select ref from registry")["ref"])))


class NamedBranches(Lab):
    """Branches people made. The registry does not know them."""

    def setUp(self):
        super().setUp()
        self.person = self.clone("person")

    def branch(self, name, path=None, text="work", merge=False):
        """Push a branch with one commit and, with `merge`, squash it."""
        self.person.run("checkout", "-q", "-B", name.replace("/", "-"), "origin/main")
        if path:
            write(self.person.path, path, text)
            self.person.run("add", "-A")
            self.person.run("commit", "-qm", name)
        self.person.run("push", "-q", "origin", f"HEAD:refs/heads/{name}")
        if merge:
            self.github.squash(self.github.open_pull(name, "main", f"{name} (squashed)", "")["number"])
            self.person.run("fetch", "-q", "origin")
        return self.person.out("rev-parse", "HEAD")

    def sweep(self, *names, apply=True):
        return {i["branch"]: i for i in self.engine().branches.named(self.github, list(names), apply)["items"]}

    def heads(self):
        return {r.removeprefix("refs/heads/") for r in self.remote_refs() if r.startswith("refs/heads/")}

    def test_named_merged_branches_go_and_the_rest_stay(self):
        tip = self.branch("fix/squashed", f"{A}/one.txt", merge=True)
        self.branch("fix/not-named", f"{A}/two.txt", merge=True)
        self.branch("old/at-main")
        self.assertFalse(self.person.is_ancestor(tip, self.person.out("rev-parse", "origin/main")), "premise: a squash")
        preview = self.sweep("fix/squashed", "old/at-main", apply=False)
        self.assertEqual({i["outcome"] for i in preview.values()}, {"would remove"})
        self.assertEqual(self.heads(), {"main", "fix/squashed", "fix/not-named", "old/at-main"})
        gone = self.sweep("fix/squashed", "old/at-main")
        self.assertEqual((gone["fix/squashed"]["outcome"], gone["fix/squashed"]["tip"]), ("REMOVED", tip), "the tip is reported, so it can be put back")
        self.assertIn("merged by pull request #", gone["fix/squashed"]["merged"])
        self.assertEqual(gone["old/at-main"]["merged"], "every commit is on the default branch")
        self.assertEqual(self.heads(), {"main", "fix/not-named"})
        logged = self.store.one("select * from cleanup_log where ref='refs/heads/fix/squashed'")
        self.assertIn(tip, logged["detail"])

    def test_work_that_is_not_on_main_is_kept(self):
        self.branch("feat/unmerged", f"{A}/new.txt")
        self.branch("feat/one-more", f"{A}/three.txt", merge=True)
        write(self.person.path, f"{A}/late.txt", "after the merge")
        self.person.run("add", "-A")
        self.person.run("commit", "-qm", "late")
        self.person.run("push", "-q", "origin", "HEAD:refs/heads/feat/one-more")
        before = self.remote_refs()
        for name, item in self.sweep("feat/unmerged", "feat/one-more").items():
            self.assertEqual((item["outcome"], item["reasons"]), ("retained", ["it holds work that is not on the default branch"]), name)
        self.assertEqual(self.remote_refs(), before)

    def test_a_branch_whose_result_main_already_has_may_go(self):
        self.branch("same/result", f"{A}/same.txt", "equal")
        self.branch("other/way", f"{A}/same.txt", "equal", merge=True)
        self.branch("same/path-other-text", f"{A}/base.txt", "different")
        out = self.sweep("same/result", "same/path-other-text")
        self.assertIn("already has every file", out["same/result"]["merged"])
        self.assertEqual(out["same/path-other-text"]["outcome"], "retained")
        self.assertEqual(self.heads(), {"main", "other/way", "same/path-other-text"})

    def test_the_default_a_protected_an_open_and_a_tracked_branch_are_kept(self):
        for name in ("guarded", "open/head", "open/base"):
            self.branch(name)
        self.github.protected.add("guarded")
        self.github.open_pull("open/head", "main", "t", "")
        self.github.open_pull("topic", "open/base", "t", "")
        self.start(self.objective(toy()))
        self.engine().run()
        ours = self.store.one("select ref from registry")["ref"].removeprefix("refs/heads/")
        before = self.remote_refs()
        out = self.sweep("main", "guarded", "open/head", "open/base", ours, "never/was")
        for name, said in {"main": "the default branch", "guarded": "protected", "open/head": "its pull request is open", "open/base": "may still merge into it", ours: "the engine tracks it", "never/was": "not on the remote"}.items():
            self.assertEqual(out[name]["outcome"], "retained", name)
            self.assertIn(said, " ".join(out[name]["reasons"]), name)
        self.assertEqual(self.remote_refs(), before)
        with self.assertRaises(Denied):
            self.git.delete_named("origin", "refs/heads/main", before["refs/heads/main"], "refs/heads/main")

    def test_it_removes_nothing_without_a_name_or_while_stopped(self):
        self.branch("old/at-main")
        with self.assertRaises(Invalid):
            self.sweep()
        with self.assertRaises(Invalid):
            self.sweep("old/*")
        self.assertEqual(self.sweep(apply=False)["old/at-main"]["outcome"], "would remove")
        self.store.set_control("automation", "stopped", "t")
        with self.assertRaises(Blocked):
            self.sweep("old/at-main")
        self.assertEqual(self.heads(), {"main", "old/at-main"})

    def test_a_branch_that_moves_after_the_check_is_kept(self):
        self.branch("fix/moves", f"{A}/one.txt", merge=True)
        branches = self.engine().branches
        real, new = branches._merged_by, {}

        def racing(*a):
            write(self.person.path, f"{A}/race.txt", "x")
            self.person.run("add", "-A")
            self.person.run("commit", "-qm", "race")
            self.person.run("push", "-q", "origin", "HEAD:refs/heads/fix/moves")
            new["oid"] = self.person.out("rev-parse", "HEAD")
            return real(*a)

        branches._merged_by = racing
        self.assertEqual(branches.named(self.github, ["fix/moves"], True)["items"][0]["outcome"], "RETAINED_NEW_HEAD")
        self.assertEqual(self.remote_refs()["refs/heads/fix/moves"], new["oid"])

    def test_the_phone_control_passes_names_as_single_arguments(self):
        fake = self.dir / "fake"
        (fake / "scripts").mkdir(parents=True)
        write(fake, "eng", '#!/bin/sh\nprintf "[%s]" "$@"\n')
        (fake / "eng").chmod(0o755)

        def control(command, names):
            return subprocess.run(["bash", str(ROOT / "scripts/eng/control.sh")], cwd=fake, env={"PATH": "/usr/bin:/bin", "COMMAND": command, "BRANCHES": names}, capture_output=True, text=True)

        self.assertEqual(control("branches-remove", "a/b  $(id) --apply").stdout, "[branches][merged][--apply][--branch=a/b][--branch=$(id)][--branch=--apply]")
        self.assertEqual(control("branches-preview", "").stdout, "[branches][merged]")
        self.assertEqual(control("branches-remove", "").returncode, 2)


if __name__ == "__main__":
    unittest.main()
