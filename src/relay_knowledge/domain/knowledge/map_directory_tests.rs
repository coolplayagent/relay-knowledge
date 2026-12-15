use super::*;

fn entry(directory: &str) -> RepositoryMapDirectory {
    RepositoryMapDirectory {
        directory: directory.to_owned(),
        purpose: "Govern repository knowledge.".to_owned(),
        content_scope: vec![format!("knowledge/{directory}/**")],
        key_files: vec![format!("knowledge/{directory}/README.md")],
        load_hint: DirectoryLoadHint::OnDemand,
        relations: Vec::new(),
        update_rule: DirectoryUpdateRule::Reviewed,
    }
}

#[test]
fn validates_confined_directory_contract() {
    let mut directories = RepositoryMapType::Knowledge
        .required_directories()
        .iter()
        .map(|directory| entry(directory))
        .collect::<Vec<_>>();
    directories[0].relations.push(DirectoryRelation {
        kind: DirectoryRelationKind::DependsOn,
        target: "knowledge:guides".to_owned(),
    });

    validate_directory_collection(RepositoryMapType::Knowledge, &directories, true)
        .expect("baseline should validate");
}

#[test]
fn rejects_missing_baseline_and_dependency_cycles() {
    let mut directories = RepositoryMapType::Knowledge
        .required_directories()
        .iter()
        .map(|directory| entry(directory))
        .collect::<Vec<_>>();
    directories[0].relations.push(DirectoryRelation {
        kind: DirectoryRelationKind::DependsOn,
        target: "knowledge:guides".to_owned(),
    });
    directories[1].relations.push(DirectoryRelation {
        kind: DirectoryRelationKind::DependsOn,
        target: "knowledge:domain".to_owned(),
    });
    assert!(
        validate_directory_collection(RepositoryMapType::Knowledge, &directories, true).is_err()
    );
    directories.pop();
    assert!(
        validate_directory_collection(RepositoryMapType::Knowledge, &directories, true).is_err()
    );
}

#[test]
fn rejects_paths_outside_governed_directory() {
    let mut directory = entry("domain");
    directory.key_files = vec!["docs/README.md".to_owned()];
    assert!(directory.validate(RepositoryMapType::Knowledge).is_err());
}

#[test]
fn indexed_knowledge_directories_bind_the_reserved_glossary_to_reviewed_content() {
    use crate::domain::KnowledgeMap;
    let mut map = KnowledgeMap::initial("2026-12-01".into());
    let mut directory = entry("handbook");
    directory.key_files = vec!["knowledge/handbook/index.md".into()];
    let directories = [directory.clone()];
    validate_directory_collection(RepositoryMapType::Knowledge, &directories, true).unwrap();
    assert!(
        validate_directory_collection(RepositoryMapType::Codespec, &directories, true).is_err()
    );
    assert!(validate_directory_collection(RepositoryMapType::Knowledge, &[], true).is_err());
    assert!(
        !RepositoryMapType::Knowledge.uses_bundle_directories(&[directory.clone(), entry("ops")])
    );

    let position = map
        .sources
        .iter()
        .position(|source| source.id == "repository-business-glossary")
        .unwrap();
    let path = "knowledge/handbook/terms/business-glossary.yaml";
    map.sources[position].uri = path.into();
    assert_eq!(
        KnowledgeMap::validate_glossary_layout(&map.sources, &directories).unwrap(),
        Some(path)
    );
    assert!(
        map.validate().is_err(),
        "an inline v1 map has no directory authority"
    );
    directory.update_rule = DirectoryUpdateRule::Generated;
    assert!(KnowledgeMap::validate_glossary_layout(&map.sources, &[directory]).is_err());
    for path in [
        "knowledge/handbook-other/business-glossary.yaml",
        "knowledge/handbook/../other/business-glossary.yaml",
        "knowledge/handbook//business-glossary.yaml",
        "knowledge/handbook/./business-glossary.yaml",
        "knowledge/handbook/%2e%2e/business-glossary.yaml",
        "knowledge/handbook/other.yaml",
        "knowledge/handbook/a\\b/business-glossary.yaml",
        "/knowledge/handbook/business-glossary.yaml",
        "knowledge/handbook/.hidden/business-glossary.yaml",
    ] {
        map.sources[position].uri = path.into();
        assert!(
            KnowledgeMap::validate_glossary_layout(&map.sources, &directories).is_err(),
            "{path}"
        );
    }
}
