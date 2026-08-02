# Authentication service runbook

## Issuer unavailable

1. Confirm the `issuer_unavailable` alert and identify the affected issuer.
2. Leave the authentication circuit breaker open; do not bypass verification.
3. Check issuer discovery and key-set endpoints from the production network.
4. After recovery, invalidate the verifier cache.
5. Send a signed canary token and confirm signature, audience, and expiry checks.
6. Close the circuit breaker and attach the canary result to the incident.

## Suspected issuer-key compromise

Rotate the issuer key, revoke the previous key identifier, invalidate every
verifier cache, and keep the circuit breaker open until a signed canary token
passes. Escalate any unexpected acceptance of the revoked key to Security.
