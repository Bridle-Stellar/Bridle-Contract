# Bridle Contract Interface

## RejectReason Order

When multiple rules fail simultaneously, the `RejectReason` is returned in the following explicit order:

1. **InvalidSignature** - The transaction signature is invalid
2. **InsufficientFunds** - The account lacks sufficient funds for the requested operation
3. **RateLimitExceeded** - The request exceeds the allowed rate limit
4. **InvalidParameters** - One or more parameters are invalid
5. **Unauthorized** - The caller lacks authorization for this operation
6. **Expired** - The request has expired
7. **Conflict** - A conflict with existing state
8. **InternalError** - An internal system error occurred

This order is deterministic and should be relied upon by dashboards and monitoring systems for consistent error handling.

## Public API

The following types, events, and function signatures are part of the public interface:

### `RejectReason`

```rust
pub enum RejectReason {
    InvalidSignature,
    InsufficientFunds,
    RateLimitExceeded,
    InvalidParameters,
    Unauthorized,
    Expired,
    Conflict,
    InternalError,
}
```

### `validate_request`

```rust
pub fn validate_request(request: &Request) -> Result<Response, RejectReason>
```

Evaluates a request against all validation rules. When multiple rules fail, returns the `RejectReason` in the order specified above.
