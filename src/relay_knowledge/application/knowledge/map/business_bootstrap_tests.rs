use super::*;
use crate::project::KNOWLEDGE_MAP_RELATIVE_PATH;

#[tokio::test]
async fn init_creates_and_then_preserves_business_glossary_without_version_churn() {
    let root = std::env::temp_dir().join(format!(
        "relay-business-bootstrap-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).await.expect("root should create");
    fs::write(
        root.join("AGENTS.md"),
        format!("Knowledge map: {KNOWLEDGE_MAP_RELATIVE_PATH}\n"),
    )
    .await
    .expect("agent contract should write");
    let service = KnowledgeMapService::new(root.clone());
    let context = RequestContext::for_interface(crate::api::InterfaceKind::Cli);

    let initialized = service.init(&context).await.expect("init should work");
    let glossary_path = root.join(crate::project::BUSINESS_GLOSSARY_RELATIVE_PATH);
    let empty = fs::read(&glossary_path)
        .await
        .expect("glossary should exist");
    let glossary =
        crate::domain::BusinessGlossary::parse(&empty).expect("empty glossary should validate");
    assert!(glossary.terms.is_empty());
    assert!(String::from_utf8_lossy(&empty).contains("#     mappings:"));
    let bootstrap = initialized
        .business_bootstrap
        .as_ref()
        .expect("authoring guidance");
    assert_eq!(
        bootstrap.default_glossary_path,
        crate::project::BUSINESS_GLOSSARY_RELATIVE_PATH
    );
    assert!(
        bootstrap
            .next_steps
            .iter()
            .any(|step| step.contains("Commit"))
    );
    let authored = "schema_version: 1\ndomains:\n  - id: sales\n    name: Sales\nterms: []\n";
    fs::write(&glossary_path, authored)
        .await
        .expect("authored glossary should write");

    let repeated = service
        .init(&context)
        .await
        .expect("repeat init should work");
    let validation = service
        .validate(&context)
        .await
        .expect("validate should run");

    assert_eq!(repeated.map_version, initialized.map_version);
    assert_eq!(fs::read_to_string(&glossary_path).await.unwrap(), authored);
    assert!(validation.valid);
    let _ = fs::remove_dir_all(root).await;
}

#[tokio::test]
async fn existing_bundle_reuses_the_routed_glossary_without_creating_default_directories() {
    use crate::domain::{DirectoryLoadHint, DirectoryUpdateRule, RepositoryMapDirectory};
    let root = std::env::temp_dir().join(format!(
        "relay-bundle-init-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let path = "knowledge/field-notes/terms/business-glossary.yaml";
    fs::create_dir_all(root.join("knowledge/field-notes/terms"))
        .await
        .unwrap();
    fs::write(root.join("AGENTS.md"), KNOWLEDGE_MAP_RELATIVE_PATH)
        .await
        .unwrap();
    fs::write(root.join("knowledge/field-notes/index.md"), "# Handbook")
        .await
        .unwrap();
    let glossary = "schema_version: 1\ndomains: [{id: ops, name: Operations}]\nterms: []\n";
    fs::write(root.join(path), glossary).await.unwrap();
    let service = KnowledgeMapService::new(root.clone());
    let context = RequestContext::for_interface(crate::api::InterfaceKind::Cli);
    let mut snapshot =
        super::super::MutableKnowledgeMap::initial(RepositoryMapType::Knowledge, "unix:1".into());
    snapshot.directories = vec![RepositoryMapDirectory {
        directory: "field-notes".into(),
        purpose: "Operational research".into(),
        content_scope: vec!["knowledge/field-notes/**".into()],
        key_files: vec!["knowledge/field-notes/index.md".into()],
        load_hint: DirectoryLoadHint::OnDemand,
        relations: vec![],
        update_rule: DirectoryUpdateRule::Reviewed,
    }];
    snapshot
        .map
        .sources
        .iter_mut()
        .find(|source| source.id == "repository-business-glossary")
        .unwrap()
        .uri = path.into();
    service.write_map(&mut snapshot).await.unwrap();
    let before = fs::read(root.join(KNOWLEDGE_MAP_RELATIVE_PATH))
        .await
        .unwrap();
    let response = service.init(&context).await.unwrap();
    assert_eq!(response.map_version, 1);
    assert_eq!(
        response.business_bootstrap.unwrap().default_glossary_path,
        path
    );
    let validation = service.validate(&context).await.unwrap();
    assert!(validation.valid, "{:?}", validation.diagnostics);
    assert_eq!(
        fs::read(root.join(KNOWLEDGE_MAP_RELATIVE_PATH))
            .await
            .unwrap(),
        before
    );
    assert_eq!(fs::read_to_string(root.join(path)).await.unwrap(), glossary);
    assert!(!root.join("knowledge/glossary").exists());
    assert!(!root.join("knowledge/domain").exists());
    fs::remove_file(root.join(path)).await.unwrap();
    assert!(service.init(&context).await.is_err());
    assert!(!root.join(path).exists());
    #[cfg(unix)]
    {
        let terms = root.join("knowledge/field-notes/terms");
        fs::remove_dir(&terms).await.unwrap();
        fs::create_dir(root.join("other")).await.unwrap();
        fs::write(root.join("other/business-glossary.yaml"), glossary)
            .await
            .unwrap();
        std::os::unix::fs::symlink(root.join("other"), &terms).unwrap();
        assert!(matches!(
            service.init(&context).await,
            Err(KnowledgeMapServiceError::UnsafePath(_))
        ));
        assert!(!service.validate(&context).await.unwrap().valid);
    }
    assert!(!root.join("knowledge/glossary").exists());
    fs::remove_dir_all(root).await.unwrap();
}
