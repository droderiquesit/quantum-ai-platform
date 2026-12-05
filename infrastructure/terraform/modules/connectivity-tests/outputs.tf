output "test_ids" {
  description = "Each declared connectivity test's id, by name."
  value       = { for name, test in google_network_management_connectivity_test.this : name => test.id }
}

output "intents" {
  description = "What each declared test expects, reachable or unreachable, by name. Known at plan, unlike the ids, so a plan can be read for which paths are checked and which way."
  value       = { for name, test in var.tests : name => test.expect }
}
