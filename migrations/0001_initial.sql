-- Headla system tables. Collections get their own real tables, created at run
-- time; these tables describe them and control who may use them.

-- One row (id = 1) holds every project setting. The API returns the typed
-- columns (`GET /settings`; the public ones also without signing in). The last
-- three columns are the project's own state and never leave the server.
CREATE TABLE headla_settings (
    id                  integer PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    -- General (public)
    project_name        text    NOT NULL DEFAULT 'Headla',
    default_language    text    NOT NULL DEFAULT 'en',
    -- Sign-in page picture (public). NULL = Headla's own artwork shipped with the admin.
    signin_image_url    text,
    signin_image_side   text    NOT NULL DEFAULT 'right'
        CHECK (signin_image_side IN ('left', 'right')),
    -- Security (private)
    -- The shortest password of an account without two-factor sign-in (NIST SP 800-63B-4
    -- section 3.1.1.2: 15); an account with it needs 12 (the code decides, never below 8).
    password_min_length integer NOT NULL DEFAULT 15
        CHECK (password_min_length BETWEEN 15 AND 128),
    -- Ask the Pwned Passwords range service (k-anonymity: only 5 characters of a SHA-1 digest
    -- leave the server) whether a new password was in a breach. Off: no outbound call.
    check_breached_passwords boolean NOT NULL DEFAULT false,
    -- Session timeouts (private), enforced on the server: a session without activity for
    -- `session_idle_hours` ends; a session ends `session_absolute_days` after sign-in however
    -- active it is, or `session_unremembered_hours` after sign-in when "Keep me signed in"
    -- was not ticked.
    session_idle_hours         integer NOT NULL DEFAULT 24  CHECK (session_idle_hours BETWEEN 1 AND 720),
    session_absolute_days      integer NOT NULL DEFAULT 30  CHECK (session_absolute_days BETWEEN 1 AND 365),
    session_unremembered_hours integer NOT NULL DEFAULT 12  CHECK (session_unremembered_hours BETWEEN 1 AND 168),
    -- Email (private): where messages are sent through. The password is encrypted
    -- with a key derived from the server secret and never leaves the server.
    smtp_host           text    NOT NULL DEFAULT '',
    smtp_port           integer NOT NULL DEFAULT 587 CHECK (smtp_port BETWEEN 1 AND 65535),
    smtp_security       text    NOT NULL DEFAULT 'starttls'
        CHECK (smtp_security IN ('none', 'starttls', 'tls')),
    smtp_username       text    NOT NULL DEFAULT '',
    smtp_password_enc   text,
    mail_from           text    NOT NULL DEFAULT '',
    -- Internal state, not a setting
    revision            bigint  NOT NULL DEFAULT 0,
    secret              text    NOT NULL,
    seeded              boolean NOT NULL DEFAULT false,
    -- The project was made by `--demo`: the admin says so in a banner
    demo                boolean NOT NULL DEFAULT false
);

CREATE TABLE headla_collections (
    collection  text    PRIMARY KEY,
    -- Lucide icon name ("file-text") and colour ("#0E9F8E"); empty = the default
    icon        text    NOT NULL DEFAULT '',
    color       text    NOT NULL DEFAULT '',
    description text    NOT NULL DEFAULT '',
    -- the collection holds exactly one item (site settings and the like)
    is_single   boolean NOT NULL DEFAULT false,
    -- field used to label an item wherever it is referenced
    title_field text,
    sort        integer NOT NULL DEFAULT 0
);

CREATE TABLE headla_fields (
    collection    text    NOT NULL REFERENCES headla_collections (collection) ON DELETE CASCADE,
    field         text    NOT NULL,
    type          text    NOT NULL,
    required      boolean NOT NULL DEFAULT false,
    readonly      boolean NOT NULL DEFAULT false,
    hidden        boolean NOT NULL DEFAULT false,
    is_unique     boolean NOT NULL DEFAULT false,
    default_value jsonb,
    choices       jsonb   NOT NULL DEFAULT '[]'::jsonb,
    -- value filled in by Headla: date-created, date-updated, user-created, user-updated or uuid
    kind          text,
    help_text     text    NOT NULL DEFAULT '',
    sort          integer NOT NULL DEFAULT 0,
    -- How the value is edited in the item form (the control) and shown in tables and pickers (the
    -- format). NULL: the one the data type gives. The options are typed in Rust and checked when a
    -- field is saved; they are stored complete (every default filled in).
    control         text,
    control_options jsonb   NOT NULL DEFAULT '{}'::jsonb,
    format          text,
    format_options  jsonb   NOT NULL DEFAULT '{}'::jsonb,
    PRIMARY KEY (collection, field)
);

-- Many-to-one links: from_collection.from_field points at to_collection.id.
CREATE TABLE headla_relations (
    id              bigserial PRIMARY KEY,
    from_collection text NOT NULL,
    from_field      text NOT NULL,
    to_collection   text NOT NULL,
    on_delete       text NOT NULL DEFAULT 'SET NULL',
    UNIQUE (from_collection, from_field),
    FOREIGN KEY (from_collection, from_field)
        REFERENCES headla_fields (collection, field) ON DELETE CASCADE
);

CREATE TABLE headla_roles (
    id           text    PRIMARY KEY,
    name         text    NOT NULL UNIQUE,
    description  text    NOT NULL DEFAULT '',
    is_superuser boolean NOT NULL DEFAULT false,
    -- People with this role must sign in with a second factor (TOTP); until they have
    -- set it up, the API only answers what the setup needs.
    require_two_factor boolean NOT NULL DEFAULT false
);

-- Built-in roles: requests without a token, and every signed-in user.
INSERT INTO headla_roles (id, name, description) VALUES
    ('anon', 'Anonymous', 'Requests without a token'),
    ('authenticated', 'Signed in', 'Every signed-in user');

CREATE TABLE headla_users (
    id            text PRIMARY KEY,
    email         text NOT NULL UNIQUE,
    first_name    text NOT NULL DEFAULT '',
    last_name     text NOT NULL DEFAULT '',
    password_hash text NOT NULL,
    status        text NOT NULL DEFAULT 'active',
    last_access   timestamptz,
    -- Raised when a password changes or the account is suspended: an access token
    -- carries the version it was made with and is refused when it is older.
    token_version integer NOT NULL DEFAULT 0,
    -- Two-factor sign-in (TOTP). The secret is encrypted with a key derived from the
    -- server secret; `totp_last_step` is the newest 30-second step already used, so a
    -- code works once.
    totp_secret_enc text,
    totp_enabled    boolean NOT NULL DEFAULT false,
    totp_last_step  bigint  NOT NULL DEFAULT 0
);

-- Recovery codes for a lost authenticator: ten per person, shown once, stored as an
-- Argon2id hash (the PHC string holds its random salt), each good for one sign-in.
CREATE TABLE headla_recovery_codes (
    id        bigserial PRIMARY KEY,
    user_id   text NOT NULL REFERENCES headla_users (id) ON DELETE CASCADE,
    code_hash text NOT NULL,
    used      timestamptz
);
CREATE INDEX headla_recovery_codes_user ON headla_recovery_codes (user_id);

-- A user may hold several roles.
CREATE TABLE headla_user_roles (
    user_id text NOT NULL REFERENCES headla_users (id) ON DELETE CASCADE,
    role_id text NOT NULL REFERENCES headla_roles (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);
CREATE INDEX headla_user_roles_role ON headla_user_roles (role_id);

-- Role x collection (or system resource such as 'headla:users') x privilege.
CREATE TABLE headla_grants (
    id         bigserial PRIMARY KEY,
    role_id    text NOT NULL REFERENCES headla_roles (id) ON DELETE CASCADE,
    collection text NOT NULL,
    privilege  text NOT NULL CHECK (privilege IN ('select', 'insert', 'update', 'delete')),
    effect     text NOT NULL DEFAULT 'allow' CHECK (effect IN ('allow', 'deny')),
    -- NULL = all columns
    columns    text[],
    UNIQUE (role_id, collection, privilege)
);

-- Row-level rules, compiled to CREATE POLICY on the collection's table.
CREATE TABLE headla_row_policies (
    id         bigserial PRIMARY KEY,
    role_id    text  NOT NULL REFERENCES headla_roles (id) ON DELETE CASCADE,
    collection text  NOT NULL REFERENCES headla_collections (collection) ON DELETE CASCADE,
    privilege  text  NOT NULL CHECK (privilege IN ('select', 'insert', 'update', 'delete')),
    name       text  NOT NULL,
    -- which existing rows are visible / affected (filter JSON)
    using_expr jsonb,
    -- what new or changed rows must satisfy (filter JSON)
    check_expr jsonb,
    UNIQUE (role_id, collection, privilege, name)
);

CREATE TABLE headla_activity (
    id         bigserial   PRIMARY KEY,
    action     text        NOT NULL,
    user_id    text,
    timestamp  timestamptz NOT NULL DEFAULT now(),
    collection text        NOT NULL,
    item       text        NOT NULL,
    -- address of the client that made the change (NULL for Headla's own work)
    ip_address text,
    -- the request that made the change (the x-request-id header)
    request_id text,
    -- changed fields of an item before and after the change (create: after only,
    -- delete: before only); NULL when nothing was recorded
    before     jsonb,
    after      jsonb
);
CREATE INDEX headla_activity_item ON headla_activity (collection, item);

-- The activity list is append-only (OWASP Logging Cheat Sheet, "Attacks on Logs", "Integrity";
-- ASVS 5.0.0 V16.4.2). A trigger refuses UPDATE, DELETE and TRUNCATE for everybody, the connection user
-- included; the one way to remove old entries is `headla_forget_activity(cutoff)`, a SECURITY DEFINER
-- function owned by the NOLOGIN role `headla_retention`, which is the only role the trigger lets delete.
-- The request roles can neither change the table nor run the function. The database owner can still
-- drop the trigger: it is a guard against the application and against SQL injection, not against the
-- person who owns the database (docs/logging.md says what to do about that).
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'headla_retention') THEN
        CREATE ROLE headla_retention NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END $$;
-- Lets a connection user that is not a superuser give the function to that role.
DO $$
BEGIN
    EXECUTE format('GRANT headla_retention TO %I', current_user);
EXCEPTION WHEN OTHERS THEN
    NULL;
END $$;

CREATE FUNCTION headla_activity_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' AND current_user = 'headla_retention' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'headla_activity is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'insufficient_privilege',
              HINT = 'Old entries are removed by headla_forget_activity() only.';
END
$$;
CREATE TRIGGER headla_activity_append_only BEFORE UPDATE OR DELETE ON headla_activity
    FOR EACH ROW EXECUTE FUNCTION headla_activity_append_only();
CREATE TRIGGER headla_activity_no_truncate BEFORE TRUNCATE ON headla_activity
    FOR EACH STATEMENT EXECUTE FUNCTION headla_activity_append_only();
REVOKE UPDATE, DELETE, TRUNCATE ON headla_activity FROM PUBLIC;

DO $$
BEGIN
    EXECUTE format('GRANT USAGE ON SCHEMA %I TO headla_retention', current_schema());
END $$;
GRANT SELECT, DELETE ON headla_activity TO headla_retention;

-- Remove the entries older than `cutoff`; how many went. The retention job calls it with the
-- configured age; the demo seed calls it to drop the entries its own seeding wrote. When an exporter
-- sends the list to a separate system (V16.4.3), `exported_to` is the id up to which every exporter
-- has sent: an entry above it is kept, whatever its age, until it was exported. NULL: no exporter.
CREATE FUNCTION headla_forget_activity(cutoff timestamptz, exported_to bigint DEFAULT NULL) RETURNS bigint
LANGUAGE sql SECURITY DEFINER SET search_path FROM CURRENT AS $$
    WITH gone AS (
        DELETE FROM headla_activity
         WHERE "timestamp" < cutoff AND (exported_to IS NULL OR id <= exported_to)
        RETURNING 1)
    SELECT count(*) FROM gone
$$;
-- Only a superuser may give a function to a role that cannot create in its schema (issue #1525), so the role may create for this one
-- statement, in the transaction of the migration, and keeps USAGE only.
DO $$
BEGIN
    EXECUTE format('GRANT CREATE ON SCHEMA %I TO headla_retention', current_schema());
END $$;
ALTER FUNCTION headla_forget_activity(timestamptz, bigint) OWNER TO headla_retention;
DO $$
BEGIN
    EXECUTE format('REVOKE CREATE ON SCHEMA %I FROM headla_retention', current_schema());
END $$;
REVOKE ALL ON FUNCTION headla_forget_activity(timestamptz, bigint) FROM PUBLIC;

-- How far each sink of the log export has been sent (`file` or `webhook`): the id of the last entry of
-- `headla_activity` that the sink has taken. The exporter moves it in the transaction that holds the
-- row, after the sink accepted the batch, so an entry is neither sent twice by two instances nor
-- skipped (the outbox relay's pattern).
CREATE TABLE headla_export_offsets (
    sink    text        PRIMARY KEY,
    last_id bigint      NOT NULL DEFAULT 0,
    updated timestamptz NOT NULL DEFAULT now()
);

-- Sign-in sessions: the refresh token (stored as a SHA-256 digest, never in clear) and what
-- the person sees in their list of sessions. `id` stays the same when the token is renewed.
CREATE TABLE headla_sessions (
    token_hash  text        PRIMARY KEY,
    id          text        NOT NULL UNIQUE,
    user_id     text        NOT NULL REFERENCES headla_users (id) ON DELETE CASCADE,
    -- The refresh token stops working at `expires` (the idle timeout after the last renewal,
    -- never after `absolute_until`); the session itself ends at `absolute_until`, whatever it does.
    expires     timestamptz NOT NULL,
    absolute_until timestamptz NOT NULL,
    -- Signed in with "Keep me signed in" (a persistent cookie and the long absolute timeout).
    persistent  boolean     NOT NULL DEFAULT true,
    user_agent  text        NOT NULL DEFAULT '',
    ip_address  text,
    created     timestamptz NOT NULL DEFAULT now(),
    last_active timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX headla_sessions_user ON headla_sessions (user_id);

-- One-time links by email: the invite of a new user, a password reset and the confirmation
-- of a new email address. Only the
-- SHA-256 digest of the secret is stored; a link works once and before it expires.
CREATE TABLE headla_one_time_tokens (
    token_hash text        PRIMARY KEY,
    user_id    text        NOT NULL REFERENCES headla_users (id) ON DELETE CASCADE,
    purpose    text        NOT NULL CHECK (purpose IN ('invite', 'reset', 'email_change')),
    -- What the link applies: the new address of an email change, the address an invite or a reset link went to,
    -- and for the tickets of a provider sign-in (`fresh`, `pending`) the method the person signed in with.
    payload    text        NOT NULL DEFAULT '',
    created    timestamptz NOT NULL DEFAULT now(),
    expires    timestamptz NOT NULL,
    used       timestamptz
);
CREATE INDEX headla_one_time_tokens_user ON headla_one_time_tokens (user_id, purpose);

-- Devices a person has signed in from (a digest of the browser's user agent), to
-- tell them when a new one signs in.
CREATE TABLE headla_devices (
    user_id     text        NOT NULL REFERENCES headla_users (id) ON DELETE CASCADE,
    fingerprint text        NOT NULL,
    user_agent  text        NOT NULL DEFAULT '',
    first_seen  timestamptz NOT NULL DEFAULT now(),
    last_seen   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, fingerprint)
);

-- API tokens for apps and scripts: a role, an optional expiry and the SHA-256
-- digest of the secret (the secret itself is shown once and never stored).
CREATE TABLE headla_api_tokens (
    id         text        PRIMARY KEY,
    name       text        NOT NULL,
    role_id    text        NOT NULL REFERENCES headla_roles (id) ON DELETE CASCADE,
    token_hash text        NOT NULL UNIQUE,
    -- the first characters of the secret, to tell tokens apart in the list
    prefix     text        NOT NULL,
    created    timestamptz NOT NULL DEFAULT now(),
    created_by text,
    expires    timestamptz,
    last_used  timestamptz,
    -- revoked tokens stay listed, so the history is kept
    revoked    timestamptz
);

-- The transactional outbox: a job or an event that a change causes is written here by the
-- same transaction as the change, so both exist or neither does. A relay (headla-jobs) moves
-- each row to the job queue and deletes it in one transaction, at least once: a row stays until
-- its job is in the queue, and the job's idempotency key (`outbox:` + id) makes a second move
-- harmless. `kind` is `job` (name, version and payload of the job) or `event` (the relay turns it
-- into the jobs its rules ask for). `due` is when the relay may take the row next (a claimed
-- event is leased until then); `attempts` counts claims.
CREATE TABLE headla_outbox (
    id           text        PRIMARY KEY,
    kind         text        NOT NULL CHECK (kind IN ('job', 'event')),
    name         text        NOT NULL,
    version      integer     NOT NULL DEFAULT 1,
    max_attempts integer     NOT NULL DEFAULT 5,
    payload      jsonb       NOT NULL,
    created      timestamptz NOT NULL DEFAULT clock_timestamp(),
    due          timestamptz NOT NULL DEFAULT now(),
    attempts     integer     NOT NULL DEFAULT 0
);
CREATE INDEX headla_outbox_due ON headla_outbox (kind, due, created);

-- The idempotent consumer pattern (microservices.io, "Pattern: Idempotent Consumer"): the ids of
-- the messages a consumer has handled. A message whose id is here is skipped, so a job that runs
-- twice (at-least-once delivery) has its effect once. `consumer` names the handler (`mail.send`).
-- `state` is `sending` from the moment a run takes the message, before its effect, and `done` once the
-- effect happened; a `sending` row that stays is a run that stopped in between, so its effect may
-- or may not have happened (docs/email.md, "A worker that stops after the send").
CREATE TABLE headla_processed_messages (
    consumer   text        NOT NULL,
    message_id text        NOT NULL,
    state      text        NOT NULL DEFAULT 'done' CHECK (state IN ('sending', 'done')),
    processed  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (consumer, message_id)
);
CREATE INDEX headla_processed_messages_processed ON headla_processed_messages (processed);

-- Background jobs. This is the schema of apalis-postgres 1.2.0 (the job queue
-- library, pinned to that exact version), kept here so every table of Headla is
-- in this one migration. The `apalis` schema is shared by every Headla schema in
-- the database (each project uses its own queue name, see headla-jobs), so the
-- block runs again for every project and has to be harmless the second time. It
-- does nothing when the objects are there: even `CREATE INDEX IF NOT EXISTS` and
-- `DROP TRIGGER IF EXISTS` lock the shared tables first, and those locks meet the
-- workers of the projects that are already running and end in "deadlock detected"
-- (one of them is aborted, a job's update or this migration). A test in
-- `headla-jobs` fails when the library's own migrations change, so this block is
-- refreshed together with the version.
CREATE EXTENSION IF NOT EXISTS hstore SCHEMA public;
CREATE SCHEMA IF NOT EXISTS apalis;

DO $apalis$
BEGIN
    IF to_regclass('apalis.workers') IS NOT NULL
       AND to_regclass('apalis.jobs') IS NOT NULL
       AND to_regprocedure('apalis.get_jobs(text,text,integer)') IS NOT NULL
       AND to_regprocedure('apalis.notify_new_jobs()') IS NOT NULL THEN
        RETURN;
    END IF;

    CREATE TABLE IF NOT EXISTS apalis.workers (
        id           text        PRIMARY KEY,
        worker_type  text        NOT NULL,
        storage_name text        NOT NULL,
        layers       text        NOT NULL DEFAULT '',
        last_seen    timestamptz NOT NULL DEFAULT now(),
        started_at   timestamptz
    );
    CREATE INDEX IF NOT EXISTS idx_apalis_workers_last_seen ON apalis.workers (last_seen);
    CREATE INDEX IF NOT EXISTS idx_apalis_workers_worker_type ON apalis.workers (worker_type);

    -- `job` holds the JSON envelope (name, version, payload) as bytes; `status` is
    -- Pending, Queued, Running, Done, Failed (retries left or used up: see
    -- `attempts` and `max_attempts`) or Killed (cancelled).
    CREATE TABLE IF NOT EXISTS apalis.jobs (
        job             bytea       NOT NULL,
        id              text        PRIMARY KEY,
        job_type        text        NOT NULL,
        status          text        NOT NULL DEFAULT 'Pending',
        attempts        integer     NOT NULL DEFAULT 0,
        max_attempts    integer     NOT NULL DEFAULT 25,
        run_at          timestamptz NOT NULL DEFAULT now(),
        last_result     jsonb,
        lock_at         timestamptz,
        lock_by         text REFERENCES apalis.workers (id),
        done_at         timestamptz,
        priority        integer     DEFAULT 0,
        idempotency_key text,
        metadata        public.hstore
    );
    CREATE INDEX IF NOT EXISTS idx_apalis_jobs_fetch_partial ON apalis.jobs (job_type, priority DESC, run_at)
        WHERE status = 'Pending' OR (status = 'Failed' AND attempts < max_attempts);
    CREATE INDEX IF NOT EXISTS idx_apalis_jobs_lock_by ON apalis.jobs (lock_by);
    CREATE INDEX IF NOT EXISTS idx_apalis_jobs_status_recent ON apalis.jobs (status, done_at DESC, run_at DESC);
    CREATE INDEX IF NOT EXISTS idx_apalis_jobs_status_type_recent ON apalis.jobs (status, job_type, done_at DESC, run_at DESC);
    -- One job per (queue, idempotency key): a repeating job queued by several
    -- instances for the same moment is stored once.
    CREATE UNIQUE INDEX IF NOT EXISTS idx_jobs_idempotency_key ON apalis.jobs (job_type, idempotency_key);

    CREATE OR REPLACE FUNCTION apalis.get_jobs(worker_id text, v_job_type text, v_job_count integer DEFAULT 5)
    RETURNS SETOF apalis.jobs LANGUAGE sql AS $get$
        WITH jobs AS (
            SELECT id
            FROM apalis.jobs
            WHERE (status = 'Pending' OR (status = 'Failed' AND attempts < max_attempts))
                AND run_at < now()
                AND job_type = v_job_type
            ORDER BY priority DESC, run_at ASC
            LIMIT v_job_count
            FOR UPDATE SKIP LOCKED
        )
        UPDATE apalis.jobs j
        SET status = 'Queued', lock_by = worker_id, lock_at = now()
        FROM jobs
        WHERE j.id = jobs.id
        RETURNING j.*;
    $get$;

    CREATE OR REPLACE FUNCTION apalis.notify_new_jobs() RETURNS trigger LANGUAGE plpgsql AS $notify$
    BEGIN
        IF NEW.run_at <= now() THEN
            PERFORM pg_notify(
                'apalis::job::insert',
                json_build_object('job_type', NEW.job_type, 'id', NEW.id, 'run_at', NEW.run_at)::text
            );
        END IF;
        RETURN NEW;
    END;
    $notify$;
    DROP TRIGGER IF EXISTS notify_workers ON apalis.jobs;
    CREATE TRIGGER notify_workers AFTER INSERT ON apalis.jobs
        FOR EACH ROW EXECUTE FUNCTION apalis.notify_new_jobs();
END
$apalis$;

-- Folded in from the migration 0002_relation_aliases.sql (issue #420): run in the same order as before.
-- One-to-many and many-to-many fields have no column: what they show is read from the other collection or from a
-- junction collection. Their row in headla_relations says where: `related_field` is, for a one-to-many, the field of
-- `to_collection` that holds the key of the item and, for a many-to-many, the field of the junction that holds the key
-- of the related item; `junction_collection` and `junction_field` name the junction and its field for the item.
ALTER TABLE headla_relations
    ADD COLUMN related_field       text,
    ADD COLUMN junction_collection text,
    ADD COLUMN junction_field      text;

-- Folded in from the migration 0003_labels_and_key_aliases.sql (issue #420): run in the same order as before.
-- Labels and renamed keys (issue #2).
--
-- A collection and a field have two names: the label, which is only text in the admin and can change at any time, and the key, which is
-- the name of the table or the column and in the API. NULL: the admin writes the key as words, as it always did.
ALTER TABLE headla_collections ADD COLUMN label text;
ALTER TABLE headla_fields ADD COLUMN label text;

-- Renaming a key renames the table or the column and every row that names it, in one transaction: the system tables that point at a
-- key follow it (ON UPDATE CASCADE) instead of the rename having to move them one by one.
ALTER TABLE headla_fields
    DROP CONSTRAINT headla_fields_collection_fkey,
    ADD CONSTRAINT headla_fields_collection_fkey FOREIGN KEY (collection)
        REFERENCES headla_collections (collection) ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE headla_row_policies
    DROP CONSTRAINT headla_row_policies_collection_fkey,
    ADD CONSTRAINT headla_row_policies_collection_fkey FOREIGN KEY (collection)
        REFERENCES headla_collections (collection) ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE headla_relations
    DROP CONSTRAINT headla_relations_from_collection_from_field_fkey,
    ADD CONSTRAINT headla_relations_from_collection_from_field_fkey FOREIGN KEY (from_collection, from_field)
        REFERENCES headla_fields (collection, field) ON DELETE CASCADE ON UPDATE CASCADE;

-- The old key of a renamed collection or field keeps working in the API until `expires_at`. For a field, `collection` is the
-- collection it belongs to (by its current key).
CREATE TABLE headla_aliases (
    id         bigserial PRIMARY KEY,
    kind       text        NOT NULL CHECK (kind IN ('collection', 'field')),
    collection text        NOT NULL DEFAULT '',
    old_key    text        NOT NULL,
    new_key    text        NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX headla_aliases_old ON headla_aliases (kind, old_key);

-- Folded in from the migration 0004_theme_preferences.sql (issue #420): run in the same order as before.
-- The look of the admin for each person (issue #124): the choice (follow the system, light, dark or their own colours) and the
-- custom theme they made (a small JSON document of a fixed list of colour names and #rrggbb values, checked before it is stored).
-- A person with no row follows the system.
CREATE TABLE headla_user_preferences (
    user_id      text  PRIMARY KEY REFERENCES headla_users (id) ON DELETE CASCADE,
    theme        text  NOT NULL DEFAULT 'system' CHECK (theme IN ('system', 'light', 'dark', 'custom')),
    custom_theme jsonb
);

-- Folded in from the migration 0005_indexes.sql (issue #420): run in the same order as before.
-- Indexes of the data model (issue #222). A field can be indexed on its own and several fields can be indexed together; each index
-- is one row here and one `CREATE INDEX` on the table, made in the same transaction. A row with one field is the `index` option of
-- that field; a row with several is an index of the collection. `fields` is the order the index has, and it follows a renamed
-- field (the repository rewrites it) and a renamed collection (ON UPDATE CASCADE).
CREATE TABLE headla_indexes (
    collection text   NOT NULL REFERENCES headla_collections (collection) ON DELETE CASCADE ON UPDATE CASCADE,
    name       text   NOT NULL,
    fields     text[] NOT NULL CHECK (cardinality(fields) BETWEEN 1 AND 8),
    PRIMARY KEY (collection, name)
);

-- Folded in from the migration 0006_admin_language.sql (issue #420): run in the same order as before.
-- The language each person chose for the admin (issue #21), next to their theme. NULL: follow the language of the browser. Only the shape
-- of a language tag is checked before it is stored; the admin says which languages it has.
ALTER TABLE headla_user_preferences ADD COLUMN language text CHECK (language IS NULL OR length(language) <= 35);

-- Folded in from the migration 0007_identities.sql (issue #420): run in the same order as before.
-- Sign-in providers (issue #127): one account, many ways to sign in.
--
-- `email_verified`: the person proved they own the address (an invite or an email change they
-- confirmed, or a provider that said so). An account made by an administrator with a password is
-- not verified until then, so a provider can never take it over by an address that matches.
ALTER TABLE headla_users ADD COLUMN email_verified boolean NOT NULL DEFAULT false;

-- A person known to a provider: the provider's id (`google`, `microsoft`, `github`, `oidc`) and the
-- subject the provider calls them (the `sub` claim, or GitHub's numeric id). One subject belongs to
-- one account. The address is what the provider said when it was linked (a note, never a key).
CREATE TABLE headla_identities (
    id        bigserial   PRIMARY KEY,
    user_id   text        NOT NULL REFERENCES headla_users (id) ON DELETE CASCADE,
    provider  text        NOT NULL,
    subject   text        NOT NULL,
    email     text        NOT NULL DEFAULT '',
    created   timestamptz NOT NULL DEFAULT now(),
    last_used timestamptz,
    UNIQUE (provider, subject)
);
CREATE INDEX headla_identities_user ON headla_identities (user_id);

-- The settings of a provider, set by an administrator. The secret is sealed with the keyring
-- (`client_secret_enc`) and never read back. `issuer` is the OpenID address (or, for GitHub, the base
-- address of its OAuth endpoints); empty means the provider's own. Sign-up: whether a person
-- who has no account may make one, with which role, and from which email domains (empty: any).
CREATE TABLE headla_auth_providers (
    id                text    PRIMARY KEY,
    enabled           boolean NOT NULL DEFAULT false,
    client_id         text    NOT NULL DEFAULT '',
    client_secret_enc text,
    issuer            text    NOT NULL DEFAULT '',
    signup_enabled    boolean NOT NULL DEFAULT false,
    signup_role       text    NOT NULL DEFAULT '',
    allowed_domains   text[]  NOT NULL DEFAULT '{}',
    trust_mfa         boolean NOT NULL DEFAULT false
);

-- A sign-in in flight: the `state` the provider sends back (only its SHA-256 digest is stored), the
-- nonce and the PKCE verifier that belong to it, what the person is doing (`sign_in`, `link`, `fresh`)
-- and, for the last two, who. A flow is used once and before `expires`.
CREATE TABLE headla_auth_flows (
    state_hash text        PRIMARY KEY,
    provider   text        NOT NULL,
    intent     text        NOT NULL,
    nonce      text        NOT NULL,
    verifier   text        NOT NULL,
    user_id    text,
    remember   boolean     NOT NULL DEFAULT true,
    -- The digest of a secret the browser keeps in a cookie from the start of the flow: only the browser that began a sign-in can finish it
    -- (RFC 9700 section 4.7, login CSRF).
    binding_hash text      NOT NULL,
    expires    timestamptz NOT NULL
);
CREATE INDEX headla_auth_flows_expires ON headla_auth_flows (expires);

-- Two more reasons for a one-time ticket: `fresh` (the person signed in with a provider again, which
-- lets them link, unlink or add a password for a few minutes) and `pending` (a provider sign-in that
-- waits for the code of the second factor).
ALTER TABLE headla_one_time_tokens DROP CONSTRAINT headla_one_time_tokens_purpose_check;
ALTER TABLE headla_one_time_tokens ADD CONSTRAINT headla_one_time_tokens_purpose_check
    CHECK (purpose IN ('invite', 'reset', 'email_change', 'fresh', 'pending'));

-- Folded in from the migration 0008_revisions.sql (issue #420): run in the same order as before.
-- Revisions, drafts and scheduled changes of items (issue #26). Only adds tables.
--
-- A revision is the whole row of an item after one change, with who made it, when, and the fields that changed. The versions of an item count
-- up from 1. The tables follow the collection they belong to when it is renamed and go with it when it is deleted. They are system tables:
-- the request roles have no right on them, so the item API reads and writes them only through the services, which check the caller's grants
-- on the collection first.
CREATE TABLE headla_revisions (
    id         bigserial   PRIMARY KEY,
    collection text        NOT NULL REFERENCES headla_collections (collection) ON DELETE CASCADE ON UPDATE CASCADE,
    item       bigint      NOT NULL,
    version    integer     NOT NULL,
    action     text        NOT NULL,
    user_id    text,
    created_at timestamptz NOT NULL DEFAULT now(),
    request_id text,
    data       jsonb       NOT NULL,
    before     jsonb       NOT NULL DEFAULT '{}'::jsonb,
    after      jsonb       NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (collection, item, version)
);

-- Changes that are saved and not live: the fields that differ from the item, one draft for each item.
CREATE TABLE headla_drafts (
    collection text        NOT NULL REFERENCES headla_collections (collection) ON DELETE CASCADE ON UPDATE CASCADE,
    item       bigint      NOT NULL,
    data       jsonb       NOT NULL,
    user_id    text,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (collection, item)
);

-- A change of an item set for a time: `publish` makes the draft live, `change` sets the fields of `changes`.
CREATE TABLE headla_schedules (
    id         bigserial   PRIMARY KEY,
    collection text        NOT NULL REFERENCES headla_collections (collection) ON DELETE CASCADE ON UPDATE CASCADE,
    item       bigint      NOT NULL,
    run_at     timestamptz NOT NULL,
    action     text        NOT NULL CHECK (action IN ('publish', 'change')),
    changes    jsonb       NOT NULL DEFAULT '{}'::jsonb,
    user_id    text,
    created_at timestamptz NOT NULL DEFAULT now(),
    state      text        NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'running', 'done', 'failed', 'cancelled')),
    error      text,
    done_at    timestamptz
);
CREATE INDEX headla_schedules_item ON headla_schedules (collection, item);
CREATE INDEX headla_schedules_due ON headla_schedules (run_at) WHERE state = 'pending';

-- Folded in from the migration 0009_webhooks.sql (issue #420): run in the same order as before.
-- Webhooks (issue #242): tell another service when content changes. A webhook has a name, an address,
-- the collections (none listed: every collection) and the events (`created`, `updated`, `deleted`)
-- it listens to, and an on/off switch. `secret_enc` is the key that signs every delivery, sealed
-- with the keyring (`headla secret rotate` seals it again) and shown to a person once, when the
-- webhook is made.
CREATE TABLE headla_webhooks (
    id          text        PRIMARY KEY,
    name        text        NOT NULL,
    url         text        NOT NULL,
    collections text[]      NOT NULL DEFAULT '{}',
    events      text[]      NOT NULL,
    enabled     boolean     NOT NULL DEFAULT true,
    secret_enc  text        NOT NULL,
    created     timestamptz NOT NULL DEFAULT now(),
    updated     timestamptz NOT NULL DEFAULT now(),
    created_by  text
);

-- One row for every attempt to deliver: which delivery it belongs to (the id the receiver also gets
-- in the body), the event, how the attempt ended and how long it took. The receiver's answer is not
-- kept, only its status. The newest rows of a webhook are kept (the delivery job prunes the rest).
CREATE TABLE headla_webhook_deliveries (
    id          text        PRIMARY KEY,
    webhook_id  text        NOT NULL REFERENCES headla_webhooks (id) ON DELETE CASCADE,
    delivery    text        NOT NULL,
    event       text        NOT NULL,
    collection  text,
    item        text,
    attempt     integer     NOT NULL,
    status      text        NOT NULL,
    http_status integer,
    error       text,
    at          timestamptz NOT NULL DEFAULT now(),
    duration_ms bigint      NOT NULL DEFAULT 0
);
CREATE INDEX headla_webhook_deliveries_by_webhook ON headla_webhook_deliveries (webhook_id, at DESC);

-- Folded in from the migration 0010_collection_groups.sql (issue #420): run in the same order as before.
-- The sidebar of the admin has folders (issue #280): a collection may name the folder it is in. The order of the collections is the `sort`
-- column that was already there; the data model editor sets both.
ALTER TABLE headla_collections ADD COLUMN group_name text;

-- Folded in from the migration 0011_collection_names.sql (issue #420): run in the same order as before.
-- A collection may say what one of its items is called and what several are called (issue #316), so the admin can write
-- "New article" and "Article saved" instead of "New item". Both are text only; none: the admin says "item" and "items".
ALTER TABLE headla_collections ADD COLUMN singular_name text, ADD COLUMN plural_name text;

-- Folded in from the migration 0012_role_words.sql (issue #420): run in the same order as before.
-- The description of the built-in role of visitors who are not signed in is in plain words (issue #106): people who manage roles read it in the
-- role list, so it does not talk about requests or tokens. A description the project has changed is left as it is.
UPDATE headla_roles SET description = 'Visitors who are not signed in' WHERE id = 'anon' AND description = 'Requests without a token';

-- Folded in from the migration 0013_search.sql (issue #420): run in the same order as before.
-- Search that is type-aware, indexed and permission-safe (issue #105). Only adds.
--
-- 1. Each field has a "searchable" switch: the search box of a list looks only in the fields that have it on. It is on for what a person reads, off for a
--    hidden field and for JSON (which can hold anything, such as a token).
-- 2. Text matching uses the trigram index of the `pg_trgm` extension (a GIN index answers `ILIKE '%word%'`; PostgreSQL 16 documentation,
--    Appendix F.35). The extension is made in the schema `public`, because an extension that lived in the schema of a project would go with it.
--    Where the extension cannot be made (no right to, or it is not installed) the search still works, with a scan of the table.
ALTER TABLE headla_fields ADD COLUMN searchable boolean NOT NULL DEFAULT true;
UPDATE headla_fields SET searchable = false WHERE hidden OR type = 'json';

DO $$
BEGIN
    CREATE EXTENSION IF NOT EXISTS pg_trgm SCHEMA public;
EXCEPTION WHEN OTHERS THEN
    RAISE NOTICE 'pg_trgm is not available (%): the search works without trigram indexes', SQLERRM;
END
$$;

-- A trigram index on one text column of a table of this project, when the extension is there. Called when a text or string field is made.
CREATE FUNCTION headla_trgm_index(tbl text, col text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    home text;
BEGIN
    SELECT n.nspname INTO home FROM pg_extension e JOIN pg_namespace n ON n.oid = e.extnamespace WHERE e.extname = 'pg_trgm';
    IF home IS NULL THEN
        RETURN;
    END IF;
    EXECUTE format('CREATE INDEX %I ON %I USING gin (%I %I.gin_trgm_ops)',
                   'headla_trgm_' || substr(md5(random()::text || clock_timestamp()::text), 1, 12), tbl, col, home);
END
$$;

-- The text and string fields that exist already get one.
DO $$
DECLARE
    f record;
BEGIN
    FOR f IN SELECT collection, field FROM headla_fields WHERE type IN ('string', 'text') LOOP
        PERFORM headla_trgm_index(f.collection, f.field);
    END LOOP;
END
$$;

-- Folded in from the migration 0014_account_lock.sql (issue #420): run in the same order as before.
-- The account lock (issue #283): an account that fails to sign in `account_lock_failures` times, from any
-- address and with a password or a two-factor code, is locked until `locked_until` (`failed_sign_ins` counts
-- the failures since the last lock or the last successful sign-in). Both are kept on the account, so every
-- instance and the administrators' list agree.
ALTER TABLE headla_users ADD COLUMN failed_sign_ins integer     NOT NULL DEFAULT 0;
ALTER TABLE headla_users ADD COLUMN locked_until    timestamptz;

-- The lock settings (private): how many failures lock an account and for how many minutes.
ALTER TABLE headla_settings ADD COLUMN account_lock_failures integer NOT NULL DEFAULT 10
    CHECK (account_lock_failures BETWEEN 3 AND 100);
ALTER TABLE headla_settings ADD COLUMN account_lock_minutes  integer NOT NULL DEFAULT 15
    CHECK (account_lock_minutes BETWEEN 1 AND 1440);

-- Folded in from the migration 0015_security_events.sql (issue #420): run in the same order as before.
-- The security events of the server log are kept in the database until every log sink has them (issue #122;
-- OWASP ASVS 5.0.0 V16.4.3; OWASP Logging Cheat Sheet, "Attacks on Logs"). Only adds.
--
-- Until now they waited in memory for the exporter, so a killed process lost the ones still queued. Each
-- event is one row here: `line` is its JSON object without the order, and `id` is the order and the offset,
-- the way `headla_activity` has them. The table is append-only like `headla_activity` (the trigger refuses
-- UPDATE, DELETE and TRUNCATE for everybody), and the one way a row goes is `headla_forget_security_events`,
-- which removes only rows that every sink has sent (the request roles have no right to run it).
CREATE TABLE headla_security_events (
    id       bigserial   PRIMARY KEY,
    -- the event as one JSON object (kind, time, event, message), written by the exporter
    line     text        NOT NULL,
    recorded timestamptz NOT NULL DEFAULT now()
);

CREATE FUNCTION headla_security_events_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' AND current_user = 'headla_retention' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'headla_security_events is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'insufficient_privilege',
              HINT = 'Sent events are removed by headla_forget_security_events() only.';
END
$$;
CREATE TRIGGER headla_security_events_append_only BEFORE UPDATE OR DELETE ON headla_security_events
    FOR EACH ROW EXECUTE FUNCTION headla_security_events_append_only();
CREATE TRIGGER headla_security_events_no_truncate BEFORE TRUNCATE ON headla_security_events
    FOR EACH STATEMENT EXECUTE FUNCTION headla_security_events_append_only();
REVOKE UPDATE, DELETE, TRUNCATE ON headla_security_events FROM PUBLIC;
GRANT SELECT, DELETE ON headla_security_events TO headla_retention;

-- Remove the events up to `exported_to`, the id that every sink has sent (the exporter asks with the lowest
-- of its security offsets). Returns how many went.
CREATE FUNCTION headla_forget_security_events(exported_to bigint) RETURNS bigint
LANGUAGE sql SECURITY DEFINER SET search_path FROM CURRENT AS $$
    WITH gone AS (
        DELETE FROM headla_security_events WHERE id <= exported_to
        RETURNING 1)
    SELECT count(*) FROM gone
$$;
-- As for headla_forget_activity: CREATE for this one statement (issue #1525).
DO $$
BEGIN
    EXECUTE format('GRANT CREATE ON SCHEMA %I TO headla_retention', current_schema());
END $$;
ALTER FUNCTION headla_forget_security_events(bigint) OWNER TO headla_retention;
DO $$
BEGIN
    EXECUTE format('REVOKE CREATE ON SCHEMA %I FROM headla_retention', current_schema());
END $$;
REVOKE ALL ON FUNCTION headla_forget_security_events(bigint) FROM PUBLIC;

-- Folded in from the migration 0016_role_uuids.sql (issue #420): run in the same order as before.
-- Roles are identified by a UUID (issue #282). Until now the id of a role was its word (`editor`), so every API client
-- and export held words that a rename would change. The word moves to `key`, a unique, renamable name for people who
-- script against the role; the id becomes a UUID version 7 that never changes. The built-in roles get the fixed ids
-- documented in docs/data-model.md. Each role moves in one step: its new row is made, every row that names the old
-- id moves to the new one, and the old row is removed, so the foreign keys hold without changing their definitions.
-- The row-level security policies are rebuilt from the grants at the next start of the server.

ALTER TABLE headla_roles ADD COLUMN key text UNIQUE;

DO $$
DECLARE
    r      record;
    new_id text;
    v_hex  text;
    v_rand text;
BEGIN
    FOR r IN
        SELECT id, name, description, is_superuser, require_two_factor
        FROM headla_roles
        WHERE id !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
        ORDER BY id
    LOOP
        IF r.id = 'anon' THEN
            new_id := '018f0000-0000-7000-8000-000000000001';
        ELSIF r.id = 'authenticated' THEN
            new_id := '018f0000-0000-7000-8000-000000000002';
        ELSE
            v_hex := lpad(to_hex((extract(epoch FROM clock_timestamp()) * 1000)::bigint), 12, '0');
            v_rand := md5(random()::text || clock_timestamp()::text || r.id);
            new_id := substr(v_hex, 1, 8) || '-' || substr(v_hex, 9, 4) || '-7' || substr(v_rand, 1, 3) || '-'
                || substr('89ab', 1 + floor(random() * 4)::int, 1) || substr(v_rand, 4, 3) || '-' || substr(v_rand, 7, 12);
        END IF;

        INSERT INTO headla_roles (id, key, name, description, is_superuser, require_two_factor)
        VALUES (new_id, NULL, 'moving ' || new_id, r.description, r.is_superuser, r.require_two_factor);

        -- Issue #747: a change of a person's roles raises their token version, so their sessions end.
        UPDATE headla_users SET token_version = token_version + 1
        WHERE id IN (SELECT user_id FROM headla_user_roles WHERE role_id = r.id);
        UPDATE headla_user_roles SET role_id = new_id WHERE role_id = r.id;
        UPDATE headla_grants SET role_id = new_id WHERE role_id = r.id;
        UPDATE headla_row_policies SET role_id = new_id WHERE role_id = r.id;
        UPDATE headla_api_tokens SET role_id = new_id WHERE role_id = r.id;
        UPDATE headla_auth_providers SET signup_role = new_id WHERE signup_role = r.id;

        DELETE FROM headla_roles WHERE id = r.id;
        UPDATE headla_roles SET name = r.name, key = r.id WHERE id = new_id;
    END LOOP;
END $$;

-- ID types (issue #286).
--
-- The ID type of a collection: `number` (the bigserial keys of every collection made before ID types), `uuid4` (a random UUID, the
-- default) or `uuid7` (a time-ordered UUID). Headla makes the UUID keys itself (PostgreSQL 16 and 17 have no uuidv7()).
ALTER TABLE headla_collections ADD COLUMN id_type text NOT NULL DEFAULT 'number';

-- The revisions, drafts and schedules of an item are keyed by the item's key as text, so they work for every ID type. `item` (a number)
-- is left empty for a UUID item.
ALTER TABLE headla_revisions ADD COLUMN item_key text NOT NULL;
ALTER TABLE headla_revisions ALTER COLUMN item DROP NOT NULL;
ALTER TABLE headla_revisions ADD CONSTRAINT headla_revisions_item_key_version UNIQUE (collection, item_key, version);

ALTER TABLE headla_drafts ADD COLUMN item_key text NOT NULL;
ALTER TABLE headla_drafts DROP CONSTRAINT headla_drafts_pkey;
ALTER TABLE headla_drafts ADD PRIMARY KEY (collection, item_key);
ALTER TABLE headla_drafts ALTER COLUMN item DROP NOT NULL;

ALTER TABLE headla_schedules ADD COLUMN item_key text NOT NULL;
ALTER TABLE headla_schedules ALTER COLUMN item DROP NOT NULL;
CREATE INDEX headla_schedules_item_key ON headla_schedules (collection, item_key);

-- A unique index on several fields: the two links of a junction collection, so one pair of items is linked once (issue #286).
ALTER TABLE headla_indexes ADD COLUMN is_unique boolean NOT NULL DEFAULT false;

-- The activity log is a system table: every entry gets a time-ordered UUID (version 7) that Headla makes (issue #286). `id` stays
-- the counter the log export resumes from: it follows the order of commits, which a key made before the commit does not. Rows that
-- are not written through Headla (the tests' own) have no key.
ALTER TABLE headla_activity ADD COLUMN key uuid UNIQUE;
-- the client (User-Agent) that made the change, cut to 300 characters (NULL for Headla's own work and for older entries)
ALTER TABLE headla_activity ADD COLUMN user_agent text;

-- Issue #418: the refresh token a session had before its last renewal, kept for a few seconds. A browser that leaves a page while
-- the server renews its session sends the replaced token from the next page before the answer with the new one has arrived; within
-- these seconds the same browser gets one access token (never another refresh token), and that use ends the grace. A
-- re-authentication clears it.
ALTER TABLE headla_sessions ADD COLUMN previous_hash text, ADD COLUMN previous_until timestamptz;
CREATE INDEX headla_sessions_previous ON headla_sessions (previous_hash) WHERE previous_hash IS NOT NULL;

-- Issue #573: a session carries the person's token version from when it was made. A renewal refuses a session whose version is
-- not the person's current one, so raising `headla_users.token_version` ends every session of the person in the same change.
-- Sessions that are already there take the version their person has now.
ALTER TABLE headla_sessions ADD COLUMN token_version integer NOT NULL DEFAULT 0;
UPDATE headla_sessions s SET token_version = u.token_version FROM headla_users u WHERE u.id = s.user_id;

-- Issue #633: an old key carries `Deprecation: @<unix time>` of the rename (RFC 9745), so the alias keeps the moment it was made.
-- Aliases that are already there take the moment of this migration.
ALTER TABLE headla_aliases ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();

-- Issue #741: a session takes its token version from the person it belongs to, always given with the insert. With no default, an
-- insert that leaves the version out fails instead of making a session of version 0. The column keeps the type of
-- `headla_users.token_version` (integer), so the two compare as they are.
ALTER TABLE headla_sessions ALTER COLUMN token_version DROP DEFAULT;

-- Issue #495: where the item form puts a field: `main` (the writing column) or `details` (the rail on wide screens). NULL: the place its
-- control gives (text and rich text in the main column, everything else in the details).
ALTER TABLE headla_fields ADD COLUMN place text CHECK (place IN ('main', 'details'));

-- Issue #853: the digests of refresh tokens no session holds any more, so the renewal limit knows a real token from a guess for an
-- idle timeout after it stopped working. A renewal or a re-authentication that drops a digest from its session keeps it as replaced
-- (`ended` false); a session that is removed keeps both its digests as ended. The nightly clean-up removes them a day after the
-- longest idle timeout. Only digests are kept, never a token.
CREATE TABLE headla_spent_tokens (
    token_hash text PRIMARY KEY,
    ended boolean NOT NULL,
    spent_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX headla_spent_tokens_spent_at ON headla_spent_tokens (spent_at);
CREATE FUNCTION headla_spend_session_tokens() RETURNS trigger LANGUAGE plpgsql SET search_path FROM CURRENT AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        INSERT INTO headla_spent_tokens (token_hash, ended)
        SELECT h, true FROM unnest(ARRAY[OLD.token_hash, OLD.previous_hash]) AS t(h) WHERE h IS NOT NULL
        ON CONFLICT (token_hash) DO UPDATE SET ended = true, spent_at = now();
        RETURN OLD;
    END IF;
    INSERT INTO headla_spent_tokens (token_hash, ended)
    SELECT h, false FROM unnest(ARRAY[OLD.token_hash, OLD.previous_hash]) AS t(h)
    WHERE h IS NOT NULL AND h IS DISTINCT FROM NEW.token_hash AND h IS DISTINCT FROM NEW.previous_hash
    ON CONFLICT (token_hash) DO UPDATE SET spent_at = now();
    RETURN NEW;
END $$;
CREATE TRIGGER headla_sessions_spend AFTER UPDATE OF token_hash, previous_hash OR DELETE ON headla_sessions
    FOR EACH ROW EXECUTE FUNCTION headla_spend_session_tokens();

-- Issue #269: how a person likes to read the admin. The size of the text (a percent of the default, by word) and the font; the words are
-- the ones `headla_core::users::reading` lists.
ALTER TABLE headla_user_preferences
    ADD COLUMN text_size text NOT NULL DEFAULT 'default' CHECK (text_size IN ('small', 'default', 'large', 'larger')),
    ADD COLUMN font      text NOT NULL DEFAULT 'default' CHECK (font IN ('default', 'atkinson'));

-- Issue #293: the language a collection's long texts are searched in, a PostgreSQL text search configuration (`english` reduces words to
-- their stems, `simple` keeps every word as written). The full-text index of each long text is made in it and made again when it changes;
-- the server checks the name against `pg_ts_config` before it is saved.
ALTER TABLE headla_collections ADD COLUMN search_language text NOT NULL DEFAULT 'simple'
    CHECK (search_language ~ '^[a-z][a-z0-9_]{0,62}$');

-- Issue #293: a long text is found by its words through its full-text index only where its `full_text` switch is on (off for a new field,
-- so a collection pays for the index only where it is wanted). The long texts that exist keep the search they had.
ALTER TABLE headla_fields ADD COLUMN full_text boolean NOT NULL DEFAULT false;
UPDATE headla_fields SET full_text = true WHERE type = 'text';

-- Issue #109: the time zone a person chose (a zone of the IANA time zone database by its one name, such as `Asia/Yangon`; NULL: the
-- project's default, else the browser's), and the project's default for people who chose none (NULL: each browser's own).
ALTER TABLE headla_user_preferences ADD COLUMN time_zone text CHECK (time_zone IS NULL OR length(time_zone) <= 64);
ALTER TABLE headla_settings ADD COLUMN default_time_zone text CHECK (default_time_zone IS NULL OR length(default_time_zone) <= 64);

-- Issue #284: the layout of a field in the item form. `width` is how much of a row it takes (`full` or `half`; NULL: as its control needs),
-- `section` is a heading that starts a section at this field (at most 80 characters), and `collapsible` lets a person fold that section.
-- A fold needs a heading.
ALTER TABLE headla_fields ADD COLUMN width text CHECK (width IN ('full', 'half'));
ALTER TABLE headla_fields ADD COLUMN section text CHECK (char_length(section) BETWEEN 1 AND 80);
ALTER TABLE headla_fields ADD COLUMN collapsible boolean NOT NULL DEFAULT false;
ALTER TABLE headla_fields ADD CONSTRAINT headla_fields_fold_needs_heading CHECK (NOT collapsible OR section IS NOT NULL);

-- Issue #95: calculated fields and form rules. A field may have a formula (an expression over the other fields of the item that the server
-- works out on every write) and rules (a JSON list of {action, when, value, message}: show, required, readonly, set a value, valid).
ALTER TABLE headla_fields ADD COLUMN formula text;
ALTER TABLE headla_fields ADD COLUMN rules jsonb NOT NULL DEFAULT '[]'::jsonb;

-- Issue #1096: the one role a role is based on (NULL: none). A role that others are based on cannot be removed, and no role is its own
-- base; a longer loop is possible here, so the chain is read only through `Snapshot::base_chain`, which ends at a role it has passed.
ALTER TABLE headla_roles ADD COLUMN based_on text REFERENCES headla_roles (id) ON DELETE RESTRICT;
ALTER TABLE headla_roles ADD CONSTRAINT headla_roles_base_is_another CHECK (based_on IS NULL OR based_on <> id);

-- Issue #1118: an access policy is a named set of permissions, kept as a row of `headla_roles` of the kind `policy`, so grants and row
-- policies can belong to it as they belong to a role. It is no role: nobody holds it, it is never an administrator and has no settings.
ALTER TABLE headla_roles ADD COLUMN kind text NOT NULL DEFAULT 'role' CHECK (kind IN ('role', 'policy'));
ALTER TABLE headla_roles ADD CONSTRAINT headla_policy_is_plain CHECK (kind = 'role' OR (NOT is_superuser AND NOT require_two_factor));

-- Issue #1119: "May use the admin". A person whose own roles all have it off cannot open a browser session of the admin; it does not
-- limit the API. It is on for every role, old and new, until someone turns it off.
ALTER TABLE headla_roles ADD COLUMN admin_access boolean NOT NULL DEFAULT true;

-- Issue #1173: the networks the people and tokens of a role may come from (`203.0.113.0/24` or one address; empty: any address). An
-- entry that is NULL, or a list of lists, is refused: the server could not read such a role, and its list would not count.
ALTER TABLE headla_roles ADD COLUMN ip_allow text[] NOT NULL DEFAULT '{}';
ALTER TABLE headla_roles ADD CONSTRAINT headla_roles_ip_allow_is_a_list CHECK (array_position(ip_allow, NULL) IS NULL);

-- Issue #1172: the presets of a grant, a JSON object of field and value (NULL: none). An allow grant for create or update fills a field in
-- with its value when the request leaves the field out.
ALTER TABLE headla_grants ADD COLUMN presets jsonb CHECK (jsonb_typeof(presets) = 'object');

-- Issue #1309: which fields of a draft or a scheduled change were filled in by presets and sent by nobody. They are worked out again when the
-- change is written, from the presets of the person who writes it.
ALTER TABLE headla_drafts ADD COLUMN presets text[] NOT NULL DEFAULT '{}';
ALTER TABLE headla_schedules ADD COLUMN presets text[] NOT NULL DEFAULT '{}';

-- Issue #1327: the access policies attached to a role: its members hold their grants too. Both columns point at `headla_roles`, so the
-- server reads a row only when `role_id` is a role and `policy_id` is a policy.
CREATE TABLE headla_role_policies (
    role_id   text NOT NULL REFERENCES headla_roles (id) ON DELETE CASCADE,
    policy_id text NOT NULL REFERENCES headla_roles (id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, policy_id)
);

-- Issue #1568: the fields that `error`, the reason of a failed scheduled change, speaks of. The reason is written for the person who set the
-- change; somebody else is told it only when they may read all of these fields.
ALTER TABLE headla_schedules ADD COLUMN error_fields text[] NOT NULL DEFAULT '{}';

-- Issue #1513: the setup offers to require two-factor sign-in for the Administrator role. The answer (yes, or "not now") is kept with the project, so
-- the notice on the first administrator's start page comes once.
ALTER TABLE headla_settings ADD COLUMN two_factor_offer_closed boolean NOT NULL DEFAULT false;

-- Issue #1515: a photo is kept without what its camera wrote beside it (the place, the time, the device), unless the project asks to keep these data.
ALTER TABLE headla_settings ADD COLUMN keep_camera_data boolean NOT NULL DEFAULT false;

-- Issue #1853: what is published is what the person who publishes has seen. Every save gives a draft the next number of one sequence, so a draft that
-- is thrown away and made again never has a version somebody saw before. A scheduled publish keeps the version it was set for; one that keeps none
-- (set before this) ends as failed.
ALTER TABLE headla_drafts ADD COLUMN version bigserial NOT NULL;
ALTER TABLE headla_schedules ADD COLUMN draft_version bigint;

-- Issue #1856: a scheduled change waits (`pending`) until the transaction that makes it has ended it, so none is `running` any more. `tries` is how
-- many runs have taken it up: one that never comes to its end does not stand before the others, and ends as failed after some tries.
ALTER TABLE headla_schedules ADD COLUMN tries integer NOT NULL DEFAULT 0;
ALTER TABLE headla_schedules DROP CONSTRAINT headla_schedules_state_check;
ALTER TABLE headla_schedules ADD CONSTRAINT headla_schedules_state_check CHECK (state IN ('pending', 'done', 'failed', 'cancelled'));

-- Issue #1863: the id of the project. The marker beside its files names it, so the clean-up of another project that uses the same folder or
-- bucket never removes them. A copy of a database has the same id until `headla project new-id` gives it one of its own.
ALTER TABLE headla_settings ADD COLUMN project_id uuid NOT NULL DEFAULT gen_random_uuid();

-- Issue #1936: the version of the draft that the last save was added to; NULL when there was none. The answer of a save names it, so that who saved can
-- tell whether somebody else saved since they looked at the draft, also when that changed only a field they may not read.
ALTER TABLE headla_drafts ADD COLUMN previous_version bigint;
