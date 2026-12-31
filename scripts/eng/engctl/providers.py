"""Bounded work sent somewhere cheaper, or refused.

An offload worker returns text for a script to check. It gets no credential,
no tool and no route to another model, and the default answer to "may this
leave the machine" is no.
"""

from __future__ import annotations

import ipaddress
import json
import urllib.error
import urllib.parse
import urllib.request

from .core import Blocked, Denied, EngError, Invalid
from .syncstate import SECRET

PRIVATE_MARKS = ("algorik", "quantum-ai-platform", "droderiquesit", "qip-", "qip_", "blueprint")


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_args, **_kwargs):
        return None


def http(url: str, body: dict | None = None, headers: dict | None = None, timeout: float = 30, proxies: dict | None = None) -> dict:
    request = urllib.request.Request(url, data=json.dumps(body).encode() if body is not None else None,
                                     headers={"Content-Type": "application/json", **(headers or {})})
    opener = urllib.request.build_opener(_NoRedirect, urllib.request.ProxyHandler(proxies if proxies is not None else {}))
    try:
        with opener.open(request, timeout=timeout) as answer:
            return json.loads(answer.read(2_000_000))
    except urllib.error.HTTPError as error:
        if 300 <= error.code < 400:
            raise Denied(f"{urllib.parse.urlsplit(url).hostname} answered with a redirect; it is not followed") from error
        if error.code == 429:
            raise Blocked(f"rate limited; retry after {error.headers.get('Retry-After', 'the provider reset')}") from error
        raise EngError(f"provider answered {error.code}") from error
    except (urllib.error.URLError, OSError, ValueError) as error:
        raise Blocked(f"provider is not reachable: {error}") from error


def screen(text: str, sensitivity: str, external: bool) -> None:
    """Refuse, not redact. A redacted proprietary rule is still that rule."""
    if SECRET.search(text):
        raise Denied("the payload holds something shaped like a credential")
    if external:
        if sensitivity not in ("public", "synthetic"):
            raise Denied(f"{sensitivity} data stays on this machine")
        found = [m for m in PRIVATE_MARKS if m in text.lower()]
        if found:
            raise Denied(f"the payload names this project ({', '.join(found)}); use a fresh synthetic example")


def check_answer(answer, schema_keys: list[str], limit: int = 20_000) -> dict:
    """Structured data or nothing. A tool request is refused, not ignored."""
    if isinstance(answer, str):
        try:
            answer = json.loads(answer)
        except ValueError as error:
            raise Invalid("the model did not return JSON") from error
    if not isinstance(answer, dict) or set(answer) != set(schema_keys):
        raise Invalid(f"the answer must have exactly the keys {sorted(schema_keys)}")
    if len(json.dumps(answer)) > limit:
        raise Invalid("the answer is over its size limit")
    return answer


class Ollama:
    """A local model over loopback. The address alone does not prove the model
    runs here, so the tag, its digest and any remote marker are checked too."""

    name = "ollama"
    external = False

    def __init__(self, url: str = "http://127.0.0.1:11434", model: str | None = None, digest: str | None = None, timeout: float = 60):
        parts = urllib.parse.urlsplit(url)
        try:
            loopback = ipaddress.ip_address(parts.hostname or "").is_loopback
        except ValueError:
            loopback = False
        if parts.scheme != "http" or not loopback:
            raise Denied(f"{url} is not a loopback address")
        self.url, self.model, self.digest, self.timeout = url.rstrip("/"), model, digest, timeout

    def discover(self) -> list[dict]:
        tags = http(f"{self.url}/api/tags", timeout=5).get("models", [])
        return [{"name": t["name"], "digest": t.get("digest"), "size": t.get("size"),
                 "remote": bool(t.get("remote_host") or t.get("remote_model")) or t["name"].endswith(("-cloud", ":cloud"))} for t in tags]

    def qualify(self) -> dict:
        found = next((t for t in self.discover() if t["name"] == self.model), None)
        if found is None:
            raise Blocked(f"{self.model} is not installed in the local server")
        if found["remote"]:
            raise Denied(f"{self.model} runs on a remote host behind the local server")
        if not self.digest or found["digest"] != self.digest:
            raise Denied(f"{self.model} has digest {found['digest']}, not the qualified one")
        return found

    def estimate(self, _prompt: str) -> int:
        return 0

    def invoke(self, prompt: str, keys: list[str], sensitivity: str = "synthetic") -> dict:
        screen(prompt, sensitivity, external=False)
        self.qualify()
        r = http(f"{self.url}/api/chat", {"model": self.model, "stream": False, "format": "json", "messages": [{"role": "user", "content": prompt}],
                                          "options": {"num_predict": 1024}}, timeout=self.timeout)
        if r.get("model") != self.model or r.get("remote_host") or r.get("remote_model"):
            raise Denied(f"{r.get('model')} answered for {self.model}")
        if (r.get("message") or {}).get("tool_calls"):
            raise Denied("the model asked for a tool")
        return {"answer": check_answer((r.get("message") or {}).get("content", ""), keys), "model": self.model,
                "usage": {"input": r.get("prompt_eval_count"), "output": r.get("eval_count")}, "usd_micro": 0}


class OpenRouterFree:
    """Automated free models for public or synthetic input only. Any price,
    any fallback and any other model is a refusal."""

    name = "openrouter"
    external = True

    def __init__(self, model: str, key: str | None, url: str = "https://openrouter.ai/api/v1", enabled: bool = False, proxies: dict | None = None):
        self.model, self.key, self.url, self.enabled, self.proxies = model, key, url, enabled, proxies

    def discover(self) -> dict:
        if not self.enabled:
            raise Denied("the free API route is disabled in models.json")
        if not self.model.endswith(":free"):
            raise Denied(f"{self.model} is not a :free entry")
        entry = next((m for m in http(f"{self.url}/models", proxies=self.proxies).get("data", []) if m.get("id") == self.model), None)
        if entry is None:
            raise Blocked(f"{self.model} is no longer listed")
        prices = entry.get("pricing") or {}
        if not {"prompt", "completion"} <= set(prices):
            raise Denied("the listing states no price; an unknown price is not zero")
        try:
            paid = {k: v for k, v in prices.items() if float(v) != 0}
        except (TypeError, ValueError) as error:
            raise Denied("the listing's price is unreadable") from error
        if paid:
            raise Denied(f"{self.model} now charges for {sorted(paid)}")
        return entry

    qualify = discover

    def invoke(self, prompt: str, keys: list[str], sensitivity: str = "private") -> dict:
        screen(prompt, sensitivity, external=True)
        self.discover()
        if not self.key:
            raise Blocked("no authorized OpenRouter identity")
        r = http(f"{self.url}/chat/completions", {
            "model": self.model, "max_tokens": 1024, "messages": [{"role": "user", "content": prompt}],
            "provider": {"allow_fallbacks": False, "data_collection": "deny", "max_price": {"prompt": 0, "completion": 0}},
        }, {"Authorization": f"Bearer {self.key}"}, proxies=self.proxies)
        cost = (r.get("usage") or {}).get("cost", 0)
        if r.get("model") not in (self.model, self.model.removesuffix(":free")) or cost:
            raise Denied(f"{r.get('model')} answered at cost {cost}")
        message = r["choices"][0]["message"]
        if message.get("tool_calls"):
            raise Denied("the model asked for a tool")
        return {"answer": check_answer(message.get("content", ""), keys), "model": r["model"], "usage": r.get("usage"), "usd_micro": 0}


class Freebuff:
    """Attended only. Its free terms need a person to start the session and
    stay; there is no unattended call to make."""

    name = "freebuff"
    external = True

    def invoke(self, *_args, **_kwargs):
        raise Denied("Freebuff's free terms need a person present; use `./eng offload export` for an owner-started exercise")


def export_exercise(text: str, target) -> None:
    """Write a sanitized exercise into a separate empty folder for a person."""
    screen(text, "synthetic", external=True)
    target.mkdir(parents=True, exist_ok=True)
    if any(target.iterdir()):
        raise Denied(f"{target} is not empty")
    (target / "EXERCISE.md").write_text(text, encoding="utf-8")
