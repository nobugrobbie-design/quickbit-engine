use quickbit_engine::ports::{EmbeddingProvider, IdGenerator, LanguageDetector};
use uuid::Uuid;

use crate::{HashEmbedding, SequentialIds, WhatlangDetector};

#[test]
fn hash_embedding_is_deterministic_and_normalized() {
    let embedder = HashEmbedding::default();

    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let first = runtime
        .block_on(embedder.embed("Billing page is slow"))
        .unwrap();
    let second = runtime
        .block_on(embedder.embed("Billing page is slow"))
        .unwrap();

    assert_eq!(first, second);
    assert_eq!(first.len(), 384);

    let norm = first.iter().map(|value| value * value).sum::<f32>().sqrt();
    assert!((norm - 1.0).abs() < 1e-5);
}

#[test]
fn matches_python_reference_vectors() {
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let embedder = HashEmbedding::default();

    let cases: &[(&str, &[(usize, f32)])] = &[
        (
            "Billing page is slow",
            &[(11, -0.434_759), (140, 0.710_606), (188, 0.553_194)],
        ),
        (
            "A página de cobrança está muito lenta",
            &[
                (188, 0.433_236),
                (279, 0.399_188),
                (299, 0.392_144),
                (363, -0.495_463),
                (383, -0.503_681),
            ],
        ),
    ];

    for (text, expected) in cases {
        let vector = runtime.block_on(embedder.embed(text)).unwrap();
        let nonzero: Vec<(usize, f32)> = vector
            .iter()
            .enumerate()
            .filter(|(_, value)| value.abs() > 1e-9)
            .map(|(index, value)| (index, *value))
            .collect();

        assert_eq!(nonzero.len(), expected.len(), "text: {text}");

        for ((index, value), (expected_index, expected_value)) in
            nonzero.iter().zip(expected.iter())
        {
            assert_eq!(index, expected_index, "index for text: {text}");
            assert!(
                (*value - *expected_value).abs() < 1e-5,
                "value {value} != {expected_value} for text: {text}"
            );
        }
    }
}

#[test]
fn empty_text_produces_zero_vector() {
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let vector = runtime
        .block_on(HashEmbedding::default().embed("   "))
        .unwrap();

    assert!(vector.iter().all(|value| *value == 0.0));
}

#[test]
fn detects_english_and_portuguese() {
    assert_eq!(
        WhatlangDetector.detect("The billing page is slow and crashes every time"),
        Some("en".to_string())
    );
    assert_eq!(
        WhatlangDetector.detect("A página de cobrança está muito lenta e quebrou"),
        Some("pt".to_string())
    );
}

#[test]
fn sequential_ids_are_deterministic() {
    let ids = SequentialIds::new();

    assert_eq!(ids.new_id(), Uuid::from_u128(0));
    assert_eq!(ids.new_id(), Uuid::from_u128(1));
}
