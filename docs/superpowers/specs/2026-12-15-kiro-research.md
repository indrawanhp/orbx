# Kiro provider: research spike

Date: 2026-12-15. Status: **verified end-to-end on this account (enterprise Entra login).**

## Verified live call (works)

```
GET https://q.us-east-1.amazonaws.com/getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST&profileArn=<urlencoded arn>
Authorization: Bearer <accessToken from kiro-auth-token-code.json>
TokenType: EXTERNAL_IDP
```

- HTTP 200 on the first variant (GET, with `profileArn`). Not tested: whether it also works without `profileArn` or without `TokenType`.
- `codewhisperer.us-east-1.amazonaws.com` closes the connection on this network (even without a token), so use the `q.<region>` host. Make the host derive from the profile ARN region and keep it overridable.
- Response (fixture: `src-tauri/src/providers/fixtures/kiro_usage.json`): `subscriptionInfo.subscriptionTitle = "KIRO PRO+"`, `usageBreakdownList[0]` = `{ resourceType: "CREDIT", currentUsageWithPrecision: 3.6, usageLimitWithPrecision: 2000.0, nextDateReset: 1798761600 (epoch seconds = 2027-01-01T00:00:00Z) }`, plus overage fields (`overageConfiguration.overageStatus = DISABLED`). `limits`, `totalUsage`, `usageBreakdown` were empty/null here.
- Percent = `currentUsageWithPrecision / usageLimitWithPrecision * 100` (use the `WithPrecision` fields; `currentUsage` is rounded). Parse defensively: pick the entry with `resourceType == "CREDIT"`, skip if limit is 0/missing.
- This account has a per-user limit (2000 credits), so pooling did not hide the quota here.

## What this machine has (verified)

- Kiro **IDE** (not kiro-cli). Nothing under `%APPDATA%\Kiro`; state is in `~/.kiro`.
- Auth file: `~/.aws/sso/cache/kiro-auth-token-code.json`
  - Fields: `accessToken` (JWT), `refreshToken`, `expiresAt` (ISO, ~1h lifetime), `authMethod`, `provider`, `tokenEndpoint`, `issuerUrl`, `clientId`, `scopes`, `externalIdpRegion`.
  - Here: `authMethod=external_idp`, `provider=ExternalIdp`, token endpoint on `login.microsoftonline.com` (Entra ID tenant), `externalIdpRegion=us-east-1`.
  - Scopes: `api://<app-id>/codewhisperer:conversations`, `.../codewhisperer:completions`, `offline_access`.
  - So this is an **enterprise** sign-in. Builder ID / social logins will have a different `authMethod` and probably a different token file; not checked here.
- Profile: `~/.kiro/logs/*/kiro.log` line `[ProfileSource] Resolved` carries `enterprise:true`, `provider:ExternalIdp`, and `profileArn = arn:aws:codewhisperer:us-east-1:<acct>:profile/<id>`. `~/.kiro/enterprise-management/*/entry.json` also has `profileArn`, with `enterpriseManagementStatus: DISABLED`.
- Hosts the IDE itself talks to (from logs): `app.kiro.dev`, `runtime.us-east-1.kiro.dev`. No usage/credit call appears in the logs.

## Where usage comes from (from third-party sources, unofficial)

Kiro has no documented public usage API. kiro-cli calls a private service operation, **GetUsageLimits** (CodeWhisperer service), and community tools reuse it.

- CodexBar (`docs/kiro.md`): `POST https://codewhisperer.us-east-1.amazonaws.com/` (Frankfurt: `https://q.eu-central-1.amazonaws.com/`), header `X-Amz-Target: AmazonCodeWhispererService.GetUsageLimits`, body `{"profileArn": ...}`, `Authorization: Bearer <access token>`. Builder ID tokens without a profile send `{}`.
- Other tools use `GET .../getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST[&profileArn=...]`.
- Response fields reported: subscription title, `usageBreakdownList[]` with `currentUsage`, `usageLimit`, `nextDateReset`, plus overage status/cap/rate.
- Fallback: `kiro-cli chat --no-interactive "/usage"` (ANSI text, fragile; kiro-cli 3 may send slash commands to the model).

Sources disagree on two points that matter for us:

1. **profileArn for enterprise accounts**: one project says sending it returns 400 for enterprise; another says omitting it returns 400. Must be tested on this account.
2. **Host drift**: kiro-cli reportedly moved to `management.<region>.kiro.dev` by default around May 2026. The IDE here uses `runtime.us-east-1.kiro.dev`. The `amazonaws.com` host may be legacy.

Enterprise tokens probably also need a `TokenType: EXTERNAL_IDP` header (seen in community gateways; unverified here).

## Open questions (need one live call to settle)

- Does `GetUsageLimits` accept this Entra token, with which host, verb, headers, and with or without `profileArn`?
- Are limits per-user or pooled at org level ("credit pooling" exists for enterprise)? A per-user tier may not exist, so the widget could need to show "pooled" or hide the ring.
- Does the response give a reset date usable as `resetsAt`?

## Proposed mapping into ORBX

`UsageTier { id: "credits", label: "Credits", percent: currentUsage / usageLimit * 100, resetsAt: nextDateReset, windowSeconds: ~monthly }`; `plan` = subscription title. One tier, monthly window.

## Token handling decision to make

The access token lives ~1h and the file is owned by Kiro. Refresh means POSTing the refresh token to Entra, which may **rotate** it and break the IDE's session. Safest first version (same spirit as the Claude provider's write-back guard): read the token read-only, call the API only while it is valid, and report `SignedOut`/`stale` when expired (the IDE refreshes it whenever it is open). Do our own refresh only if that proves too flaky.

## Next steps

1. One live probe of GetUsageLimits (needs the user's go-ahead; it sends the local bearer token to AWS).
2. Save a redacted response as `src-tauri/src/providers/fixtures/kiro_usage.json`.
3. Write the short implementation plan and `kiro.rs` against the `Provider` trait.
