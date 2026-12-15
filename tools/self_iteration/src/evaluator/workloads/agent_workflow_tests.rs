use super::{agent_query_command, agent_workflow_case_in_profile, fallback_ratio};

#[test]
fn profile_selection_and_fallback_ratio_enforce_workflow_budgets() {
    let full_case = serde_json::json!({"profile": "full"});
    let exhaustive_case = serde_json::json!({"profile": "exhaustive"});

    assert!(agent_workflow_case_in_profile("full", &full_case));
    assert!(!agent_workflow_case_in_profile("fast", &full_case));
    assert!(!agent_workflow_case_in_profile("full", &exhaustive_case));
    assert_eq!(fallback_ratio(0, 0), 0.0);
    assert_eq!(fallback_ratio(2, 4), 0.5);
}

#[test]
fn query_command_keeps_filters_and_freshness_explicit() {
    let step = serde_json::json!({
        "query": "Service",
        "kind": "definition",
        "path_filters": ["src"],
        "language_filters": ["rust"]
    });

    let command = agent_query_command(
        std::path::Path::new("relay-knowledge"),
        "repo",
        "HEAD",
        &step,
    );

    assert!(command.windows(2).any(|pair| pair == ["--path", "src"]));
    assert!(
        command
            .windows(2)
            .any(|pair| pair == ["--language", "rust"])
    );
    assert!(
        command
            .windows(2)
            .any(|pair| pair == ["--freshness", "wait-until-fresh"])
    );
}

#[test]
fn zero_maximum_rejects_fallback_in_both_case_and_key_metric() {
    use super::{AgentWorkflowMetrics, agent_budget_failures};
    let case = serde_json::json!({"max_text_fallback_ratio":0.0, "max_source_reads":0});
    let mut metrics = AgentWorkflowMetrics {
        total_context_hits: 5,
        ..Default::default()
    };
    assert!(agent_budget_failures(&case, &metrics).is_empty());
    assert!(
        metrics
            .clone()
            .into_metric_observations(&case)
            .iter()
            .all(|m| !m.key_budget_failed())
    );
    metrics.text_fallback_hits = 1;
    metrics.source_reads = 1;
    let failures = agent_budget_failures(&case, &metrics);
    assert_eq!(failures.len(), 2);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("max_text_fallback_ratio actual=0.200 budget=0.000"))
    );
    let observations = metrics.into_metric_observations(&case);
    let exceeded: Vec<_> = observations
        .iter()
        .filter(|m| m.key_budget_failed())
        .collect();
    assert_eq!(exceeded.len(), 2);
    assert!(
        exceeded
            .iter()
            .all(|m| m.budget == Some(0.0) && m.score() == 0.0)
    );
    assert!(
        observations
            .iter()
            .any(|m| m.name.ends_with("tool_calls") && m.budget.is_none())
    );
}
