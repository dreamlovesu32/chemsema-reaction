use chemcore_engine::parse_document_json;
use chemcore_reaction::{build_bundle, IMPORT_SCHEMA};

#[test]
fn ccjs_builds_versioned_bundle_with_direct_molecule_and_text_data() {
    let document = parse_document_json(
        r##"{
          "format":{"name":"chemcore","version":"0.1","unit":"pt"},
          "document":{"id":"doc_test","title":"test","page":{"width":300,"height":200,"background":"#fff"}},
          "style":{},
          "objects":[
            {"id":"obj_mol","type":"molecule","name":"reactant","visible":true,"transform":{"translate":[10,20],"rotate":0,"scale":[1,1]},"payload":{"resourceRef":"mol","bbox":[0,0,54,20]}},
            {"id":"obj_product","type":"molecule","name":"product","visible":true,"transform":{"translate":[220,20],"rotate":0,"scale":[1,1]},"payload":{"resourceRef":"mol","bbox":[0,0,54,20]}},
            {"id":"obj_text","type":"text","visible":true,"transform":{"translate":[100,5],"rotate":0,"scale":[1,1]},"payload":{"bbox":[0,0,80,16],"text":"80 °C"}},
            {"id":"obj_arrow","type":"line","visible":true,"transform":{"translate":[0,0],"rotate":0,"scale":[1,1]},"payload":{"points":[[100,30],[200,30]],"head":"end","tail":"none"}},
            {"id":"obj_rule","type":"line","visible":true,"transform":{"translate":[0,0],"rotate":0,"scale":[1,1]},"meta":{"import":{"cdxml":{"kind":"arrow"}}},"payload":{"points":[[10,150],[290,150]],"head":"none","tail":"none"}}
          ],
          "resources":{"mol":{"type":"molecule_fragment2d","encoding":"chemcore.molecule.fragment2d","data":{"schema":"chemcore.molecule.fragment2d","bbox":[0,0,54,20],"nodes":[{"id":"n1","element":"C","atomicNumber":6,"position":[0,10],"charge":0,"numHydrogens":3},{"id":"n2","element":"O","atomicNumber":8,"position":[54,10],"charge":0,"numHydrogens":1}],"bonds":[{"id":"b1","begin":"n1","end":"n2","order":1,"strokeWidth":0.6,"lineStyles":{},"lineWeights":{}}]}}}
        }"##,
    )
    .unwrap();
    let bundle = build_bundle(
        &document,
        "test.ccjs".to_string(),
        "ccjs".to_string(),
        "abc".to_string(),
    )
    .unwrap();
    assert_eq!(bundle.schema, IMPORT_SCHEMA);
    assert_eq!(bundle.molecules.len(), 2);
    assert_eq!(bundle.molecules[0].object_id, "obj_mol");
    assert!(bundle.molecules[0].molblock2d.contains("M  END"));
    assert_eq!(bundle.texts[0].text, "80 °C");
    assert_eq!(bundle.texts[0].bounds, Some([100.0, 5.0, 180.0, 21.0]));
    assert_eq!(bundle.arrows.len(), 1);
    assert_eq!(bundle.reactions.len(), 1);
    assert_eq!(bundle.reactions[0].reactant_molecule_ids, ["obj_mol"]);
    assert_eq!(bundle.reactions[0].product_molecule_ids, ["obj_product"]);
}

#[test]
fn no_table_screening_page_is_fully_matched_in_rust() {
    let molecule = r#"{"type":"molecule_fragment2d","encoding":"chemcore.molecule.fragment2d","data":{"schema":"chemcore.molecule.fragment2d","bbox":[0,0,20,20],"nodes":[{"id":"n1","element":"C","atomicNumber":6,"position":[0,10],"charge":0,"numHydrogens":3},{"id":"n2","element":"O","atomicNumber":8,"position":[20,10],"charge":0,"numHydrogens":1}],"bonds":[{"id":"b1","begin":"n1","end":"n2","order":1,"strokeWidth":0.6,"lineStyles":{},"lineWeights":{}}]}}"#;
    let json = format!(
        r##"{{
          "format":{{"name":"chemcore","version":"0.1","unit":"pt"}},
          "document":{{"id":"doc_screen","title":"screen","page":{{"width":200,"height":200,"background":"#fff"}}}},
          "style":{{}},
          "objects":[
            {{"id":"sub","type":"molecule","visible":true,"transform":{{"translate":[10,40],"rotate":0,"scale":[1,1]}},"payload":{{"resourceRef":"mol","bbox":[0,0,20,20]}}}},
            {{"id":"prod","type":"molecule","visible":true,"transform":{{"translate":[90,40],"rotate":0,"scale":[1,1]}},"payload":{{"resourceRef":"mol","bbox":[0,0,20,20]}}}},
            {{"id":"l1","type":"molecule","visible":true,"transform":{{"translate":[15,110],"rotate":0,"scale":[1,1]}},"payload":{{"resourceRef":"mol","bbox":[0,0,20,20]}}}},
            {{"id":"l2","type":"molecule","visible":true,"transform":{{"translate":[55,110],"rotate":0,"scale":[1,1]}},"payload":{{"resourceRef":"mol","bbox":[0,0,20,20]}}}},
            {{"id":"cond","type":"text","visible":true,"transform":{{"translate":[40,5],"rotate":0,"scale":[1,1]}},"payload":{{"bbox":[0,0,80,20],"text":"Cu(CH3CN)4PF6 (5 mol%), Ligand (12 mol%), K2CO3 (2 equiv), N2, 50oC"}}}},
            {{"id":"l1_label","type":"text","visible":true,"transform":{{"translate":[10,135],"rotate":0,"scale":[1,1]}},"payload":{{"bbox":[0,0,30,30],"text":"L1\n10 % yield\n0% ee"}}}},
            {{"id":"l2_label","type":"text","visible":true,"transform":{{"translate":[50,135],"rotate":0,"scale":[1,1]}},"payload":{{"bbox":[0,0,30,30],"text":"L2\nNO reaction"}}}},
            {{"id":"arrow","type":"line","visible":true,"transform":{{"translate":[0,0],"rotate":0,"scale":[1,1]}},"payload":{{"points":[[40,50],[80,50]],"head":"end","tail":"none"}}}}
          ],
          "resources":{{"mol":{molecule}}}
        }}"##
    );
    let document = parse_document_json(&json).unwrap();
    let bundle = build_bundle(
        &document,
        "screen.ccjs".to_string(),
        "ccjs".to_string(),
        "abc".to_string(),
    )
    .unwrap();
    assert_eq!(bundle.matcher.as_deref(), Some("matcher3"));
    assert_eq!(bundle.records.len(), 2);
    assert_eq!(bundle.records[0].temperature, Some(50.0));
    assert_eq!(bundle.records[0].atmosphere, "N2");
    assert_eq!(bundle.records[0].results[0].yield_percent, Some(10.0));
    assert_eq!(bundle.records[0].results[0].ee, Some(0.0));
    assert!(bundle.records[0].results[0].chemical.molblock2d.is_some());
    assert_eq!(
        bundle.records[1].results[0].yield_label.as_deref(),
        Some("n.d.")
    );
    assert_eq!(
        bundle.records[0]
            .components
            .iter()
            .filter(|component| component.role.as_deref() == Some("ligand"))
            .count(),
        1
    );
    let ligand = bundle.records[0]
        .components
        .iter()
        .find(|component| component.role.as_deref() == Some("ligand"))
        .unwrap();
    assert_eq!(ligand.equiv, Some(12.0));
    assert_eq!(ligand.equiv_unit, "mol%");
    assert_eq!(ligand.chemical.label.as_deref(), Some("L1"));
    assert!(bundle.records[0]
        .components
        .iter()
        .any(|component| { component.chemical.label.as_deref() == Some("Cu(CH3CN)4PF6") }));
}
