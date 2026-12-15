# Each required measurement and completion must occur once. Duplicates
# cannot replace missing evidence from a different phase.
def completed($phase):
  (.repository + "_" + $phase + "_index_completion") as $name |
  [.commands[] | select(.name == $name)] |
  length == 1 and .[0].exit_code == 0;

def within_budget($phase):
  (.repository + "_" + $phase + "_index_ms") as $name |
  [.metrics[] | select(.name == $name)] |
  length == 1 and (.[0] |
    (.value | type == "number" and . >= 0) and
    (.budget | type == "number" and . > 0) and .value <= .budget);

def measured_build:
  .progress.phase_timings_ms |
  type == "object" and
  ([.workflow, .snapshot, .parse_and_write, .incremental_apply,
    .reference_groups, .calls_and_search, .other_finalization,
    .business_projection, .software_projection, .maintenance] |
    all(.[]; type == "number" and . >= 0 and . == floor)) and
  .workflow > 0 and
  .workflow >= (.snapshot + .parse_and_write + .incremental_apply +
    .reference_groups + .calls_and_search + .other_finalization +
    .business_projection + .software_projection + .maintenance);
.product_binary_profile == "release" and
.evaluation.product_binary_profile == "release" and
(.evaluation.product_binary_path | endswith("target/release/relay-knowledge")) and
([.evaluation.gates[] | select(.passed | not)] | length) == 0 and
any(.evaluation.gates[];
  .name == "code_index_persistence_performance_suite" and .passed == true) and
any(.evaluation.gates[];
  .name == "configuration_scan_work_suite" and .passed == true) and
any(.evaluation.metrics[];
  .name == "code_index_persistence_performance_suite_ms" and
  .key == true and .budget == 30000 and .value <= .budget) and
([.evaluation.cases[] | select(.passed | not)] | length) == 0 and
any(.evaluation.cases[];
  .case_id == "index_performance_many_topics_heading" and .passed == true) and
any(.evaluation.cases[];
  .case_id == "index_performance_many_topics_last_heading" and .passed == true) and
any(.evaluation.repositories[];
  .repository == "index_performance_many_topics" and
  (.index_summary | measured_build) and
  .index_summary.progress.phase_timings_ms.software_projection > 0 and
  .index_summary.indexed_file_count == 256 and
  .index_summary.progress.checkpoint_file_count == 256 and
  .index_summary.symbol_count == 65536 and
  .index_summary.degraded_file_count == 0 and
  completed("cold") and
  within_budget("cold")) and
any(.evaluation.cases[];
  .case_id == "index_performance_many_calls_tail_caller" and .passed == true) and
any(.evaluation.cases[];
  .case_id == "index_performance_many_calls_repeated_reference" and .passed == true) and
any(.evaluation.cases[];
  .case_id == "index_performance_many_calls_changed_caller" and .passed == true) and
any(.evaluation.repositories[];
  .repository == "index_performance_many_calls" and
  (.index_summary.cold.summary | measured_build) and
  (.index_summary.incremental.summary | measured_build) and
  .index_summary.cold.summary.progress.phase_timings_ms.parse_and_write > 0 and
  .index_summary.incremental.summary.progress.phase_timings_ms.incremental_apply > 0 and
  all(.index_summary.cold.summary, .index_summary.incremental.summary;
    .progress.phase_timings_ms.calls_and_search > 0 and
    .progress.phase_timings_ms.reference_groups > 0) and
  .index_summary.cold.summary.indexed_file_count == 128 and
  .index_summary.cold.summary.reference_count >= 40961 and
  .index_summary.cold.summary.degraded_file_count == 0 and
  .index_summary.incremental.summary.indexed_file_count == 128 and
  .index_summary.incremental.summary.reference_count >= 40961 and
  .index_summary.incremental.summary.degraded_file_count == 0 and
  .index_summary.incremental.summary.changed_path_count == 64 and
  .index_summary.incremental.summary.progress.blob_read_count == 64 and
  .index_summary.incremental.summary.progress.parsed_file_count == 64 and
  .index_summary.incremental.summary.progress.batch_count >= 2 and
  .index_summary.incremental.summary.progress.batch_count ==
    .index_summary.incremental.checkpoint.incremental_summary.batch_count and
  completed("cold") and
  completed("incremental") and
  within_budget("cold") and
  within_budget("initialization_incremental")) and
([.evaluation.repositories[] |
  select(.repository == "index_performance_many_files")] | length) == 1 and
(.evaluation.repositories[] |
  select(.repository == "index_performance_many_files") |
  (.index_summary.cold.summary | measured_build) and
  (.index_summary.incremental.summary | measured_build) and
  (.index_summary.cold.task.state == "succeeded") and
  (.index_summary.cold.checkpoint.state == "completed") and
  (.index_summary.incremental.summary.changed_path_count == 3) and
  (.index_summary.incremental.summary.progress.blob_read_count == 2) and
  (.index_summary.incremental.summary.progress.parsed_file_count == 2) and
  completed("cold") and
  completed("incremental") and
  within_budget("cold") and
  within_budget("cold_register") and
  within_budget("initialization_incremental"))
