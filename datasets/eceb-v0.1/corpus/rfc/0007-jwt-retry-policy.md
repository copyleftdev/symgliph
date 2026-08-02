# RFC 0007: JWT issuer retry policy

## Decision

JWT verification may retry an unavailable issuer at most three attempts with
exponential backoff beginning at 50 milliseconds. Invalid signatures are never
retried. Exhausted availability retries open the authentication circuit breaker
and fail the request closed.

## Rationale

Three attempts tolerate a brief discovery outage without allowing authentication
traffic to amplify an issuer failure. The circuit breaker protects both systems
and prevents an unavailable identity service from becoming an authorization
bypass.

## Recovery

Issuer-key rotation requires the on-call engineer to invalidate the verifier
cache, restore the circuit breaker only after a signed canary token succeeds,
and retain the incident identifier in the deployment record.
