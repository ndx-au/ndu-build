pub fn total(samples: &[u64]) -> u64 {
    samples.iter().copied().sum()
}

#[test]
fn counts_samples() {
    assert_eq!(total(&[3, 2, 4]), 9);
}
