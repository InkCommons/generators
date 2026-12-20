use inkcommons_gen_core::*;
use inkcommons_gen_text::Text;
#[test]
fn languages() {
    for language in ["fr", "en"] {
        let c = Config {
            domain: "natural-language".into(),
            language: language.into(),
            strategy: Strategy::Coverage,
            count: 8,
            ..Default::default()
        };
        let b = run(&Text, &c, |_| {}).unwrap();
        assert_eq!(b.records.len(), 8);
        for p in &b.records {
            assert!(p.view.features.iter().any(|f| f.starts_with("grapheme:")));
            assert!(
                p.view
                    .features
                    .iter()
                    .any(|f| f.starts_with("word-length:"))
            );
        }
    }
}
