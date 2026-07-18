use chemcore_engine::parse_document_json;
use chemrecords_importer::{build_bundle, IMPORT_SCHEMA};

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
