-- Production Multi-Tenant SaaS Billing Schema (PostgreSQL 16)
-- Exercises schema-qualified tables, inline & table-level FKs, PK/UK/NOT NULL, and ALTER TABLE FKs.

CREATE TABLE IF NOT EXISTS "billing"."organizations" (
    id UUID PRIMARY KEY,
    slug VARCHAR(120) UNIQUE NOT NULL,
    billing_email VARCHAR(255) NOT NULL,
    tier VARCHAR(32) NOT NULL DEFAULT 'pro',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL
);

CREATE TABLE IF NOT EXISTS "billing"."plans" (
    id UUID PRIMARY KEY,
    code VARCHAR(64) UNIQUE NOT NULL,
    name VARCHAR(120) NOT NULL,
    monthly_cents BIGINT NOT NULL,
    seat_limit INTEGER NOT NULL
);

/* Core active subscription tying an organization to a pricing plan */
CREATE TABLE IF NOT EXISTS "billing"."subscriptions" (
    id UUID PRIMARY KEY,
    org_id UUID NOT NULL REFERENCES billing.organizations(id),
    plan_id UUID NOT NULL,
    status VARCHAR(32) NOT NULL,
    seats INTEGER NOT NULL DEFAULT 1,
    renews_at TIMESTAMP WITH TIME ZONE NOT NULL,
    CONSTRAINT fk_sub_plan FOREIGN KEY (plan_id) REFERENCES billing.plans(id)
);

CREATE TABLE IF NOT EXISTS "billing"."invoices" (
    id UUID PRIMARY KEY,
    subscription_id UUID NOT NULL REFERENCES billing.subscriptions(id),
    invoice_no VARCHAR(64) UNIQUE NOT NULL,
    total_cents BIGINT NOT NULL,
    currency CHAR(3) NOT NULL DEFAULT 'USD',
    paid_at TIMESTAMP WITH TIME ZONE
);

CREATE TABLE IF NOT EXISTS "billing"."payments" (
    id UUID PRIMARY KEY,
    invoice_id UUID NOT NULL,
    provider_ref VARCHAR(128) UNIQUE NOT NULL,
    amount_cents BIGINT NOT NULL,
    state VARCHAR(24) NOT NULL
);

CREATE TABLE IF NOT EXISTS "billing"."usage_events" (
    id BIGSERIAL PRIMARY KEY,
    subscription_id UUID NOT NULL REFERENCES billing.subscriptions(id),
    metric VARCHAR(64) NOT NULL,
    quantity BIGINT NOT NULL,
    recorded_at TIMESTAMP WITH TIME ZONE NOT NULL
);

ALTER TABLE billing.payments
    ADD CONSTRAINT fk_payments_invoice FOREIGN KEY (invoice_id) REFERENCES billing.invoices(id);
