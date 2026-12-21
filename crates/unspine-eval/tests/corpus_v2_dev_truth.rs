//! Integration test ensuring every `corpus/v2/dev/*.truth.json` file deserializes
//! cleanly via `unspine_eval::load_book_truth` (strictly dev split only; never touches `test/`).

use std::path::PathBuf;
use unspine_eval::load_book_truth;

#[test]
fn all_corpus_v2_dev_truth_files_load_cleanly() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dev_dir = manifest_dir.join("../../corpus/v2/dev");
    assert!(
        dev_dir.is_dir(),
        "expected corpus/v2/dev at {}",
        dev_dir.display()
    );

    let mut truth_files: Vec<PathBuf> = std::fs::read_dir(&dev_dir)
        .expect("read corpus/v2/dev")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".truth.json"))
        })
        .collect();
    truth_files.sort();

    assert_eq!(
        truth_files.len(),
        29,
        "expected 29 dev truth files (24 original + 5 authentic real scans), found {}",
        truth_files.len()
    );

    for path in &truth_files {
        let doc = load_book_truth(path).unwrap_or_else(|e| {
            panic!("failed to load {}: {e}", path.display());
        });
        assert!(
            !doc.book_id.is_empty(),
            "empty book_id in {}",
            path.display()
        );
        assert!(doc.pages > 0, "pages == 0 in {}", path.display());
        for seam in &doc.sample_cross_page_seams {
            assert!(
                seam.tail.chars().count() >= 8 && seam.head.chars().count() >= 8,
                "too-short seam in {}: {:?}",
                doc.book_id,
                seam.id
            );
        }
        assert!(
            !doc.reference_text_pages.is_empty(),
            "empty reference_text_pages in {}",
            doc.book_id
        );
    }
}
