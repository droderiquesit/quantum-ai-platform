# Tests retired with these workflows

Each test below read or ran a workflow in this directory. The owner approved
retiring them on 2026-12-31 because the workflow they held no longer runs.
A workflow brought back must bring back its tests: they are in the git history
at `0e0cde5b`, in `backend/crates/tests/qip-acceptance/tests/<suite>.rs`.

Nothing in the new pipeline deploys, applies Terraform, bakes an image, mirrors
an image, signs an artifact, scans with CodeQL or builds an SBOM, so none of
the properties below is checked anywhere today.

## rules.yml (checks the rulesets GitHub applies)

`branch_rules`

- `the_checker_passes_applied_rulesets_and_fails_each_missing_rule`

## deploy.yml (build, sign, promote to Cloud Run)

`cicd_102_attestation_check`

- `the_signing_step_attests_a_digest_read_back_from_the_registry_never_a_tag`
- `the_signing_step_run_against_a_stub_registry_signs_the_digest_and_only_when_there_is_one`
- `a_comment_quoting_the_signing_line_does_not_stand_in_for_the_line`

`deploy_gate_needs`

- `the_deploys_images_job_needs_the_simulation_gate_and_the_gate_job_runs_the_simulation_suites`

`deploy_provenance`

- `a_ci_run_started_by_a_pull_request_or_from_a_fork_cannot_start_a_deployment`
- `a_deployment_whose_ci_run_did_not_succeed_is_refused_on_both_paths`
- `a_deployment_whose_simulation_or_performance_gate_did_not_succeed_is_refused`
- `a_dispatched_deployment_trusts_only_a_ci_run_started_by_a_push`
- `a_high_or_critical_finding_stops_an_image_before_it_is_signed_on_every_path`
- `deploy_rebuilds_the_portal_uncached_and_compares_it_with_the_committed_script_and_list`
- `the_copy_to_the_secondary_registry_runs_only_when_one_is_declared_and_only_after_signing`
- `the_identity_step_derives_the_secondary_registry_from_the_build_tfvars_and_refuses_a_malformed_one`
- `the_signed_digest_is_copied_to_the_secondary_registry_and_refused_unless_it_reads_back_identical`
- `a_dispatch_from_any_branch_but_the_default_is_refused_before_signing_once_the_patch_is_applied`
- `a_signing_job_cannot_start_unless_the_default_branch_guard_ran`
- `every_shape_that_evaded_the_guard_scan_is_refused_and_the_plain_forms_are_admitted`

`gitops`

- `every_pipeline_built_image_is_still_in_deploy_yml_s_build_matrix`
- `the_pipeline_no_longer_moves_a_service_and_still_signs_attests_and_refuses_prod`

`infrastructure`

- `a_promotion_to_a_later_environment_never_builds`
- `every_binary_the_workspace_builds_is_in_the_image_matrix_or_excluded_by_name`
- `every_image_the_matrix_builds_has_a_workload_that_runs_it`
- `nothing_deploys_that_has_not_passed_the_test_suite`
- `nothing_is_excluded_from_the_image_matrix_and_built_by_it`
- `production_is_never_deployed_automatically`
- `the_deployment_pipeline_passes_source_date_epoch_to_docker_build`
- `the_pipeline_builds_an_image_for_every_workload_it_deploys`

`pipeline_waivers`

- `every_registry_repository_has_a_workflow_that_publishes_to_it`

`release_step_patches`

- `deploy_and_vendor_workflows_sign_with_the_hsm_attestor_key`

## infra.yml (Terraform plan, apply, bootstrap, seeding, IAP)

`cicd_governance`

- `terraform_apply_and_destroy_consume_saved_plans_not_auto_approve`
- `the_change_window_step_judges_the_saved_plan_between_plan_and_apply`

`deploy_provenance`

- `an_infrastructure_apply_of_a_commit_ci_has_not_passed_is_refused`

`gitops`

- `every_secret_a_run_service_references_is_seeded_or_named_by_the_seeding_step`
- `the_bootstrap_applies_only_where_gitops_is_enabled_and_only_from_the_workflow_that_refuses_prod`
- `the_prod_refusal_in_the_infrastructure_workflow_refuses_prod_when_it_is_run`

`infra_change_window`

- `a_one_line_run_apply_is_seen`
- `an_ungated_apply_chained_or_continued_onto_a_step_is_refused`
- `every_terraform_apply_in_infra_yml_follows_a_change_window_judgement_of_its_plan`
- `teardowns_pre_plan_acts_delete_no_core_resource_type`
- `teardowns_pre_plan_acts_precede_its_destroy_plan_and_window_judgement`

`infrastructure`

- `a_credential_with_no_version_is_seeded_before_the_apply_that_resolves_it`
- `a_grant_dispatch_admits_only_a_person_and_only_to_iap`
- `a_missing_kargo_credential_warns_and_skips_the_chain_rather_than_failing_the_job_before_the_iap_gate`
- `a_seed_dispatch_never_binds_its_inputs_where_the_runner_prints_them_masks_them_as_read_refuses_a_live_key_and_writes_only_into_an_unheld_slot`
- `a_seed_dispatch_reaches_no_step_that_grants_writes_state_or_applies`
- `a_urls_dispatch_reaches_no_step_that_writes`
- `every_run_service_s_template_is_stamped_with_its_secret_versions_between_the_sync_and_the_health_wait`
- `no_service_can_be_left_tainted_because_terraform_no_longer_creates_one`
- `the_bootstrap_has_exactly_one_exit_handler_so_its_diagnostic_can_never_be_replaced`
- `the_bootstrap_reads_kargos_webhook_secret_name_from_its_certificate`
- `the_control_plane_and_the_applications_are_two_dispatches_of_one_step`
- `the_diagnose_action_reaches_no_step_that_writes`
- `the_gcloud_beta_component_is_installed_because_the_iap_gates_update_fallback_calls_it`
- `the_grant_member_test_reports_a_deleted_a_bypassed_and_a_second_match`
- `the_iap_state_is_read_back_as_the_run_googleapis_com_iap_enabled_annotation_because_no_gcloud_track_projects_iapenabled`
- `the_infrastructure_workflow_cannot_touch_production`
- `the_infrastructure_workflow_reports_no_resource_count_it_did_not_read`
- `the_infrastructure_workflows_marker_refusal_is_an_equality_and_admits_a_project_named_after_it`
- `the_seeding_step_never_writes_a_value_for_a_credential_that_names_another_account`
- `the_teardown_stops_the_meter_and_touches_nothing_that_scales_to_zero`
- `the_workflow_grants_itself_the_reads_before_terraform_refreshes_with_them`

`release_step_patches`

- `the_grant_dispatch_patch_admits_only_a_group_and_never_suggests_a_user`

## drift.yml (scheduled drift plan)

`drift_plan`

- `drift_is_planned_on_a_schedule_and_on_demand`
- `the_drift_workflow_can_only_plan`
- `the_drift_workflow_plans_dev_and_nothing_else`
- `no_agent_starts_the_drift_workflow`
- `a_non_empty_plan_fails_the_run_and_a_clean_one_passes`

## vendor.yml (mirror and attest third-party images)

`egress`

- `one_image_the_critical_gate_refuses_fails_the_run_and_starves_no_other_line`
- `only_an_attestation_conflict_is_absorbed_and_every_other_signing_failure_is_fatal`
- `the_vendor_workflow_attests_every_platform_manifest_and_not_only_the_index`

## fleet.yml (agent fleet apply)

`infra_change_window`

- `the_fleet_apply_is_dev_only_prints_its_plan_and_requires_confirm`

## image.yml (execution-node boot image)

`infrastructure`

- `a_dispatch_input_cannot_carry_a_second_line_into_a_shell_the_bake_runs`
- `every_download_this_bake_hashes_refuses_an_error_page_rather_than_staging_it`
- `every_file_the_boot_image_installs_is_attested_pinned_or_from_the_reviewed_branch`
- `the_image_build_set_patch_only_adds_the_identity_output_and_changes_no_gate`

## codeql-analysis.yml

`infrastructure`

- `static_analysis_gates_ci_and_deploy_reads_it_by_name`

`pipeline_waivers`

- `codeql_analysis_is_configured_for_security_scanning`

## ci.yml (a job the new CI does not have)

`pipeline_scripts`

- `the_test_job_uploads_the_replay_and_benchmark_output_as_an_artifact`

`release_step_patches`

- `the_lane_manifest_patch_keeps_the_scripts_job_on_a_full_clone_and_validates_the_round_manifest`

## deploy.yml (build, sign, promote to Cloud Run) and infra.yml

`prod_guard`

- `prod_is_refused_on_every_trigger_by_deploy_and_infra`

## every workflow scripts/agent-policy.json refuses to agents

`release_step_patches`

- `every_refused_workflow_holds_its_guard_job_to_its_pin`
- `every_workflow_patch_in_the_release_sequence_keeps_the_pins_true`
- `the_credential_workflows_patch_guards_every_workflow_it_refuses_to_agents`
- `the_credential_workflows_patch_node_suite_passes_on_the_applied_chain`

## agent-boundary.yml

`release_step_patches`

- `a_mutated_selfcheck_job_in_the_patched_tree_fails_the_per_job_check`
- `the_selfcheck_patch_adds_a_dispatchable_job_that_cannot_fail_open`

## model-pack-publish.yml

`release_step_patches`

- `the_model_pack_upload_patch_applies_after_the_release_chain_it_follows`
- `the_post_deploy_download_names_what_the_upload_step_uploaded`

## agent-sandbox.yml

`release_step_patches`

- `the_sandbox_drill_step_runs_after_the_verdict_through_the_lane_wrapper_with_five_arms`
- `the_sandbox_workflow_the_release_leaves_passes_the_guards_sandbox_rule`

## Node tests, and the workflow half of tests that remain

- `scripts/agent-guard.test.mjs`: "every workflow patch in the release
  sequence keeps the pins true" (the patches edit archived workflows) and "the
  committed agent sandbox workflow passes the sandbox rule" (`agent-sandbox.yml`;
  the rule itself is still tested on fixtures).
- `documentation::the_blueprint_views_are_what_their_sources_render_to` keeps
  its requirement views and loses the component register, whose archived rows
  name archived workflows.

- `ledger_reads_flip` keeps the patch order and loses the invariant that read
  infra.yml's seed step.
- `release_step_patches`: `a_committed_configuration_arms_the_spine_sender`,
  `the_event_fabric_broker_patch_applies_after_the_node_and_declares_the_broker`,
  the ledgerd deploy patch's test and the role-and-model patch's test keep
  everything but their reads of infra.yml, deploy.yml and agent-boundary.yml.
  The three broker-bake tests now read the job pinned in
  `scripts/agent-guard-pins/image-broker.yml.txt`.
- The release patches are applied without their `.github/workflows/` hunks and
  without the files listed in `REWRITTEN_UNDER_A_PATCH`
  (`qip-acceptance/src/lib.rs`).

- `cicd_governance::a_pull_request_that_changes_a_rule_must_name_it_and_ci_refuses_one_that_does_not`
  is now `the_pull_request_template_asks_which_rule_a_change_edits`. The owner
  dropped the check that refused such a pull request, and the agent boundary.

## Rewritten under a new name

| Was | Is |
|---|---|
| `infra_change_window::no_workflow_other_than_infra_yml_applies_terraform` and `drift_plan::drift_workflow_has_no_non_plan_terraform_or_cloud_write_step` | `drift_plan::no_workflow_and_no_engine_job_changes_the_cloud` |
| `agent_sandbox_credentials::the_agent_sandbox_workflow_grants_contents_read_and_nothing_else` | `the_jobs_that_run_a_changes_own_code_are_granted_reads_and_nothing_else` |
| `agent_sandbox_credentials::the_agent_sandbox_workflow_names_no_secret_oidc_token_or_environment` | `a_pull_requests_code_meets_no_secret_and_an_agent_meets_only_its_own_credential` |
| `agent_sandbox_credentials::every_checkout_in_the_agent_sandbox_drops_the_repository_token` | `every_checkout_beside_a_changes_own_code_drops_the_repository_token` |
| `gitops::every_image_deploy_yml_has_never_built_is_still_unbuilt_and_still_in_the_matrix` | `every_image_nothing_has_built_is_still_unpinned_somewhere` |
| `model_pack_workflow::the_publish_workflows_own_model_pack_calls_sign_and_verify_a_pack` | `the_three_publishing_steps_sign_and_verify_a_pack` |
