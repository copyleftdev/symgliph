pub struct AuthVerifier {
    issuer: String,
}

impl AuthVerifier {
    pub fn verify(&self, token: &str) -> Result<Claims, AuthError> {
        let mut delay_ms = 50;
        for attempt in 1..=3 {
            match self.fetch_and_validate(token) {
                Ok(claims) => return Ok(claims),
                Err(AuthError::IssuerUnavailable) if attempt < 3 => {
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                    delay_ms *= 2;
                }
                Err(error) => return Err(error),
            }
        }
        Err(AuthError::IssuerUnavailable)
    }

    fn fetch_and_validate(&self, token: &str) -> Result<Claims, AuthError> {
        validate_signature_and_audience(token, &self.issuer)
    }
}

pub struct Claims;

pub enum AuthError {
    IssuerUnavailable,
    InvalidSignature,
}

fn validate_signature_and_audience(
    _token: &str,
    _issuer: &str,
) -> Result<Claims, AuthError> {
    Ok(Claims)
}
