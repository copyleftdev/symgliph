pub fn verify_digest(expected: &str, actual: &str) -> bool {
    expected == actual
}

pub fn expand_verified(expected: &str, actual: &str) -> Option<&'static str> {
    verify_digest(expected, actual).then_some("verified context")
}
