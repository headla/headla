--
-- PostgreSQL database dump
--


-- Dumped from database version 16.16 (Ubuntu 16.16-0ubuntu0.24.04.1)
-- Dumped by pg_dump version 16.16 (Ubuntu 16.16-0ubuntu0.24.04.1)

SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

--
-- Name: headla_release_fixture; Type: SCHEMA; Schema: -; Owner: -
--

CREATE SCHEMA headla_release_fixture;


--
-- Name: headla_activity_append_only(); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_activity_append_only() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' AND current_user = 'headla_retention' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'headla_activity is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'insufficient_privilege',
              HINT = 'Old entries are removed by headla_forget_activity() only.';
END
$$;


--
-- Name: headla_forget_activity(timestamp with time zone, bigint); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_forget_activity(cutoff timestamp with time zone, exported_to bigint DEFAULT NULL::bigint) RETURNS bigint
    LANGUAGE sql SECURITY DEFINER
    SET search_path TO 'headla_release_fixture'
    AS $$
    WITH gone AS (
        DELETE FROM headla_activity
         WHERE "timestamp" < cutoff AND (exported_to IS NULL OR id <= exported_to)
        RETURNING 1)
    SELECT count(*) FROM gone
$$;


--
-- Name: headla_forget_items(); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_forget_items() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'headla_release_fixture', 'pg_temp'
    SET plan_cache_mode TO 'force_custom_plan'
    AS $$
DECLARE
    coll text := TG_TABLE_NAME;
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        DELETE FROM headla_revisions k WHERE k.collection = coll;
DELETE FROM headla_drafts k WHERE k.collection = coll;
DELETE FROM headla_schedules k WHERE k.collection = coll;

    ELSE
        DELETE FROM headla_revisions k USING gone g WHERE k.collection = coll AND k.item_key = g.id::text;
DELETE FROM headla_drafts k USING gone g WHERE k.collection = coll AND k.item_key = g.id::text;
DELETE FROM headla_schedules k USING gone g WHERE k.collection = coll AND k.item_key = g.id::text;

    END IF;
    RETURN NULL;
END $$;


--
-- Name: headla_forget_security_events(bigint); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_forget_security_events(exported_to bigint) RETURNS bigint
    LANGUAGE sql SECURITY DEFINER
    SET search_path TO 'headla_release_fixture'
    AS $$
    WITH gone AS (
        DELETE FROM headla_security_events WHERE id <= exported_to
        RETURNING 1)
    SELECT count(*) FROM gone
$$;


--
-- Name: headla_security_events_append_only(); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_security_events_append_only() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' AND current_user = 'headla_retention' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'headla_security_events is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'insufficient_privilege',
              HINT = 'Sent events are removed by headla_forget_security_events() only.';
END
$$;


--
-- Name: headla_spend_session_tokens(); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_spend_session_tokens() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'headla_release_fixture'
    AS $$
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


--
-- Name: headla_trgm_index(text, text); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_trgm_index(tbl text, col text) RETURNS void
    LANGUAGE plpgsql
    AS $$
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


--
-- Name: headla_user_links_check(); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_user_links_check() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'headla_release_fixture'
    AS $$
DECLARE
    link record;
    held text;
BEGIN
    FOR link IN SELECT from_field FROM headla_relations WHERE from_collection = TG_TABLE_NAME AND to_collection = 'users' LOOP
        held := to_jsonb(NEW) ->> link.from_field;
        IF held IS NOT NULL AND NOT EXISTS (SELECT 1 FROM headla_users u WHERE u.id = held) THEN
            RAISE EXCEPTION USING ERRCODE = 'foreign_key_violation',
                MESSAGE = format('insert or update on table "%s" violates the link of "%s" to the users', TG_TABLE_NAME, link.from_field),
                DETAIL = format('Key (%s)=(%s) is not present in table "headla_users".', link.from_field, held);
        END IF;
    END LOOP;
    RETURN NEW;
END $$;


--
-- Name: headla_user_links_clear(); Type: FUNCTION; Schema: headla_release_fixture; Owner: -
--

CREATE FUNCTION headla_release_fixture.headla_user_links_clear() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'headla_release_fixture'
    AS $_$
DECLARE
    link record;
BEGIN
    FOR link IN SELECT from_collection, from_field FROM headla_relations WHERE to_collection = 'users' LOOP
        EXECUTE format('UPDATE %I SET %I = NULL WHERE %I::text = $1', link.from_collection, link.from_field, link.from_field)
            USING OLD.id;
    END LOOP;
    RETURN OLD;
END $_$;


SET default_tablespace = '';

SET default_table_access_method = heap;

--
-- Name: _sqlx_migrations; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture._sqlx_migrations (
    version bigint NOT NULL,
    description text NOT NULL,
    installed_on timestamp with time zone DEFAULT now() NOT NULL,
    success boolean NOT NULL,
    checksum bytea NOT NULL,
    execution_time bigint NOT NULL
);


--
-- Name: articles; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.articles (
    id bigint NOT NULL,
    title text,
    slug text,
    status text,
    author bigint,
    body text,
    views bigint,
    featured boolean,
    published_on timestamp with time zone,
    tags jsonb,
    date_created timestamp with time zone,
    date_updated timestamp with time zone,
    cover bigint
);


--
-- Name: articles_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.articles_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: articles_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.articles_id_seq OWNED BY headla_release_fixture.articles.id;


--
-- Name: authors; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.authors (
    id bigint NOT NULL,
    name text,
    email text,
    bio text,
    user_id uuid,
    date_created timestamp with time zone
);


--
-- Name: authors_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.authors_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: authors_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.authors_id_seq OWNED BY headla_release_fixture.authors.id;


--
-- Name: files; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.files (
    id bigint NOT NULL,
    title text,
    filename text,
    type text,
    size bigint,
    width bigint,
    height bigint,
    checksum text,
    description text,
    storage uuid,
    uploaded_by text,
    date_created timestamp with time zone
);


--
-- Name: files_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.files_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: files_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.files_id_seq OWNED BY headla_release_fixture.files.id;


--
-- Name: fx_authors; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_authors (
    id bigint NOT NULL,
    name text
);


--
-- Name: fx_authors_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_authors_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_authors_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_authors_id_seq OWNED BY headla_release_fixture.fx_authors.id;


--
-- Name: fx_books; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_books (
    id bigint NOT NULL,
    title text,
    author bigint
);


--
-- Name: fx_books_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_books_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_books_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_books_id_seq OWNED BY headla_release_fixture.fx_books.id;


--
-- Name: fx_invoices; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_invoices (
    id bigint NOT NULL,
    label text,
    "order" bigint
);


--
-- Name: fx_invoices_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_invoices_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_invoices_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_invoices_id_seq OWNED BY headla_release_fixture.fx_invoices.id;


--
-- Name: fx_members; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_members (
    id bigint NOT NULL,
    name text
);


--
-- Name: fx_members_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_members_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_members_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_members_id_seq OWNED BY headla_release_fixture.fx_members.id;


--
-- Name: fx_orders; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_orders (
    id bigint NOT NULL,
    number text
);


--
-- Name: fx_orders_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_orders_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_orders_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_orders_id_seq OWNED BY headla_release_fixture.fx_orders.id;


--
-- Name: fx_posts; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_posts (
    id bigint NOT NULL,
    title text
);


--
-- Name: fx_posts_fx_tags; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_posts_fx_tags (
    id bigint NOT NULL,
    fx_posts_id bigint,
    fx_tags_id bigint,
    link_order uuid
);


--
-- Name: fx_posts_fx_tags_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_posts_fx_tags_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_posts_fx_tags_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_posts_fx_tags_id_seq OWNED BY headla_release_fixture.fx_posts_fx_tags.id;


--
-- Name: fx_posts_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_posts_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_posts_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_posts_id_seq OWNED BY headla_release_fixture.fx_posts.id;


--
-- Name: fx_profiles; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_profiles (
    id bigint NOT NULL,
    bio text,
    member bigint
);


--
-- Name: fx_profiles_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_profiles_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_profiles_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_profiles_id_seq OWNED BY headla_release_fixture.fx_profiles.id;


--
-- Name: fx_tags; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_tags (
    id bigint NOT NULL,
    name text
);


--
-- Name: fx_tags_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_tags_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_tags_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_tags_id_seq OWNED BY headla_release_fixture.fx_tags.id;


--
-- Name: fx_types; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.fx_types (
    id bigint NOT NULL,
    text_s text,
    text_l text,
    int_n bigint,
    float_n numeric,
    flag boolean,
    moment timestamp with time zone,
    ident uuid,
    doc jsonb
);


--
-- Name: fx_types_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.fx_types_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: fx_types_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.fx_types_id_seq OWNED BY headla_release_fixture.fx_types.id;


--
-- Name: headla_activity; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_activity (
    id bigint NOT NULL,
    action text NOT NULL,
    user_id text,
    "timestamp" timestamp with time zone DEFAULT now() NOT NULL,
    collection text NOT NULL,
    item text NOT NULL,
    ip_address text,
    request_id text,
    before jsonb,
    after jsonb,
    key uuid,
    user_agent text
);


--
-- Name: headla_activity_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_activity_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_activity_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_activity_id_seq OWNED BY headla_release_fixture.headla_activity.id;


--
-- Name: headla_aliases; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_aliases (
    id bigint NOT NULL,
    kind text NOT NULL,
    collection text DEFAULT ''::text NOT NULL,
    old_key text NOT NULL,
    new_key text NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT headla_aliases_kind_check CHECK ((kind = ANY (ARRAY['collection'::text, 'field'::text])))
);


--
-- Name: headla_aliases_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_aliases_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_aliases_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_aliases_id_seq OWNED BY headla_release_fixture.headla_aliases.id;


--
-- Name: headla_api_tokens; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_api_tokens (
    id text NOT NULL,
    name text NOT NULL,
    role_id text NOT NULL,
    token_hash text NOT NULL,
    prefix text NOT NULL,
    created timestamp with time zone DEFAULT now() NOT NULL,
    created_by text,
    expires timestamp with time zone,
    last_used timestamp with time zone,
    revoked timestamp with time zone
);


--
-- Name: headla_auth_flows; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_auth_flows (
    state_hash text NOT NULL,
    provider text NOT NULL,
    intent text NOT NULL,
    nonce text NOT NULL,
    verifier text NOT NULL,
    user_id text,
    remember boolean DEFAULT true NOT NULL,
    binding_hash text NOT NULL,
    expires timestamp with time zone NOT NULL
);


--
-- Name: headla_auth_providers; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_auth_providers (
    id text NOT NULL,
    enabled boolean DEFAULT false NOT NULL,
    client_id text DEFAULT ''::text NOT NULL,
    client_secret_enc text,
    issuer text DEFAULT ''::text NOT NULL,
    signup_enabled boolean DEFAULT false NOT NULL,
    signup_role text DEFAULT ''::text NOT NULL,
    allowed_domains text[] DEFAULT '{}'::text[] NOT NULL,
    trust_mfa boolean DEFAULT false NOT NULL
);


--
-- Name: headla_collections; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_collections (
    collection text NOT NULL,
    icon text DEFAULT ''::text NOT NULL,
    color text DEFAULT ''::text NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    is_single boolean DEFAULT false NOT NULL,
    title_field text,
    sort integer DEFAULT 0 NOT NULL,
    label text,
    group_name text,
    singular_name text,
    plural_name text,
    id_type text DEFAULT 'number'::text NOT NULL,
    search_language text DEFAULT 'simple'::text NOT NULL,
    CONSTRAINT headla_collections_search_language_check CHECK ((search_language ~ '^[a-z][a-z0-9_]{0,62}$'::text))
);


--
-- Name: headla_devices; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_devices (
    user_id text NOT NULL,
    fingerprint text NOT NULL,
    user_agent text DEFAULT ''::text NOT NULL,
    first_seen timestamp with time zone DEFAULT now() NOT NULL,
    last_seen timestamp with time zone DEFAULT now() NOT NULL
);


--
-- Name: headla_drafts; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_drafts (
    collection text NOT NULL,
    item bigint,
    data jsonb NOT NULL,
    user_id text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    item_key text NOT NULL,
    presets text[] DEFAULT '{}'::text[] NOT NULL,
    version bigint NOT NULL,
    previous_version bigint
);


--
-- Name: headla_drafts_version_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_drafts_version_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_drafts_version_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_drafts_version_seq OWNED BY headla_release_fixture.headla_drafts.version;


--
-- Name: headla_export_offsets; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_export_offsets (
    sink text NOT NULL,
    last_id bigint DEFAULT 0 NOT NULL,
    updated timestamp with time zone DEFAULT now() NOT NULL
);


--
-- Name: headla_fields; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_fields (
    collection text NOT NULL,
    field text NOT NULL,
    type text NOT NULL,
    required boolean DEFAULT false NOT NULL,
    readonly boolean DEFAULT false NOT NULL,
    hidden boolean DEFAULT false NOT NULL,
    is_unique boolean DEFAULT false NOT NULL,
    default_value jsonb,
    choices jsonb DEFAULT '[]'::jsonb NOT NULL,
    kind text,
    help_text text DEFAULT ''::text NOT NULL,
    sort integer DEFAULT 0 NOT NULL,
    control text,
    control_options jsonb DEFAULT '{}'::jsonb NOT NULL,
    format text,
    format_options jsonb DEFAULT '{}'::jsonb NOT NULL,
    label text,
    searchable boolean DEFAULT true NOT NULL,
    place text,
    full_text boolean DEFAULT false NOT NULL,
    width text,
    section text,
    collapsible boolean DEFAULT false NOT NULL,
    formula text,
    rules jsonb DEFAULT '[]'::jsonb NOT NULL,
    CONSTRAINT headla_fields_fold_needs_heading CHECK (((NOT collapsible) OR (section IS NOT NULL))),
    CONSTRAINT headla_fields_place_check CHECK ((place = ANY (ARRAY['main'::text, 'details'::text]))),
    CONSTRAINT headla_fields_section_check CHECK (((char_length(section) >= 1) AND (char_length(section) <= 80))),
    CONSTRAINT headla_fields_width_check CHECK ((width = ANY (ARRAY['full'::text, 'half'::text])))
);


--
-- Name: headla_grants; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_grants (
    id bigint NOT NULL,
    role_id text NOT NULL,
    collection text NOT NULL,
    privilege text NOT NULL,
    effect text DEFAULT 'allow'::text NOT NULL,
    columns text[],
    presets jsonb,
    CONSTRAINT headla_grants_effect_check CHECK ((effect = ANY (ARRAY['allow'::text, 'deny'::text]))),
    CONSTRAINT headla_grants_presets_check CHECK ((jsonb_typeof(presets) = 'object'::text)),
    CONSTRAINT headla_grants_privilege_check CHECK ((privilege = ANY (ARRAY['select'::text, 'insert'::text, 'update'::text, 'delete'::text])))
);


--
-- Name: headla_grants_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_grants_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_grants_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_grants_id_seq OWNED BY headla_release_fixture.headla_grants.id;


--
-- Name: headla_identities; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_identities (
    id bigint NOT NULL,
    user_id text NOT NULL,
    provider text NOT NULL,
    subject text NOT NULL,
    email text DEFAULT ''::text NOT NULL,
    created timestamp with time zone DEFAULT now() NOT NULL,
    last_used timestamp with time zone
);


--
-- Name: headla_identities_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_identities_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_identities_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_identities_id_seq OWNED BY headla_release_fixture.headla_identities.id;


--
-- Name: headla_indexes; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_indexes (
    collection text NOT NULL,
    name text NOT NULL,
    fields text[] NOT NULL,
    is_unique boolean DEFAULT false NOT NULL,
    CONSTRAINT headla_indexes_fields_check CHECK (((cardinality(fields) >= 1) AND (cardinality(fields) <= 8)))
);


--
-- Name: headla_one_time_tokens; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_one_time_tokens (
    token_hash text NOT NULL,
    user_id text NOT NULL,
    purpose text NOT NULL,
    payload text DEFAULT ''::text NOT NULL,
    created timestamp with time zone DEFAULT now() NOT NULL,
    expires timestamp with time zone NOT NULL,
    used timestamp with time zone,
    CONSTRAINT headla_one_time_tokens_purpose_check CHECK ((purpose = ANY (ARRAY['invite'::text, 'reset'::text, 'email_change'::text, 'fresh'::text, 'pending'::text])))
);


--
-- Name: headla_outbox; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_outbox (
    id text NOT NULL,
    kind text NOT NULL,
    name text NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    max_attempts integer DEFAULT 5 NOT NULL,
    payload jsonb NOT NULL,
    created timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    due timestamp with time zone DEFAULT now() NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    CONSTRAINT headla_outbox_kind_check CHECK ((kind = ANY (ARRAY['job'::text, 'event'::text])))
);


--
-- Name: headla_processed_messages; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_processed_messages (
    consumer text NOT NULL,
    message_id text NOT NULL,
    state text DEFAULT 'done'::text NOT NULL,
    processed timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT headla_processed_messages_state_check CHECK ((state = ANY (ARRAY['sending'::text, 'done'::text])))
);


--
-- Name: headla_recovery_codes; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_recovery_codes (
    id bigint NOT NULL,
    user_id text NOT NULL,
    code_hash text NOT NULL,
    used timestamp with time zone
);


--
-- Name: headla_recovery_codes_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_recovery_codes_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_recovery_codes_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_recovery_codes_id_seq OWNED BY headla_release_fixture.headla_recovery_codes.id;


--
-- Name: headla_relations; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_relations (
    id bigint NOT NULL,
    from_collection text NOT NULL,
    from_field text NOT NULL,
    to_collection text NOT NULL,
    on_delete text DEFAULT 'SET NULL'::text NOT NULL,
    related_field text,
    junction_collection text,
    junction_field text
);


--
-- Name: headla_relations_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_relations_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_relations_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_relations_id_seq OWNED BY headla_release_fixture.headla_relations.id;


--
-- Name: headla_revisions; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_revisions (
    id bigint NOT NULL,
    collection text NOT NULL,
    item bigint,
    version integer NOT NULL,
    action text NOT NULL,
    user_id text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    request_id text,
    data jsonb NOT NULL,
    before jsonb DEFAULT '{}'::jsonb NOT NULL,
    after jsonb DEFAULT '{}'::jsonb NOT NULL,
    item_key text NOT NULL
);


--
-- Name: headla_revisions_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_revisions_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_revisions_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_revisions_id_seq OWNED BY headla_release_fixture.headla_revisions.id;


--
-- Name: headla_role_policies; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_role_policies (
    role_id text NOT NULL,
    policy_id text NOT NULL
);


--
-- Name: headla_roles; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_roles (
    id text NOT NULL,
    name text NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    is_superuser boolean DEFAULT false NOT NULL,
    require_two_factor boolean DEFAULT false NOT NULL,
    key text,
    based_on text,
    kind text DEFAULT 'role'::text NOT NULL,
    admin_access boolean DEFAULT true NOT NULL,
    ip_allow text[] DEFAULT '{}'::text[] NOT NULL,
    CONSTRAINT headla_policy_is_plain CHECK (((kind = 'role'::text) OR ((NOT is_superuser) AND (NOT require_two_factor)))),
    CONSTRAINT headla_roles_base_is_another CHECK (((based_on IS NULL) OR (based_on <> id))),
    CONSTRAINT headla_roles_ip_allow_is_a_list CHECK ((array_position(ip_allow, NULL::text) IS NULL)),
    CONSTRAINT headla_roles_kind_check CHECK ((kind = ANY (ARRAY['role'::text, 'policy'::text])))
);


--
-- Name: headla_row_policies; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_row_policies (
    id bigint NOT NULL,
    role_id text NOT NULL,
    collection text NOT NULL,
    privilege text NOT NULL,
    name text NOT NULL,
    using_expr jsonb,
    check_expr jsonb,
    CONSTRAINT headla_row_policies_privilege_check CHECK ((privilege = ANY (ARRAY['select'::text, 'insert'::text, 'update'::text, 'delete'::text])))
);


--
-- Name: headla_row_policies_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_row_policies_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_row_policies_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_row_policies_id_seq OWNED BY headla_release_fixture.headla_row_policies.id;


--
-- Name: headla_schedules; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_schedules (
    id bigint NOT NULL,
    collection text NOT NULL,
    item bigint,
    run_at timestamp with time zone NOT NULL,
    action text NOT NULL,
    changes jsonb DEFAULT '{}'::jsonb NOT NULL,
    user_id text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    error text,
    done_at timestamp with time zone,
    item_key text NOT NULL,
    presets text[] DEFAULT '{}'::text[] NOT NULL,
    error_fields text[] DEFAULT '{}'::text[] NOT NULL,
    draft_version bigint,
    tries integer DEFAULT 0 NOT NULL,
    CONSTRAINT headla_schedules_action_check CHECK ((action = ANY (ARRAY['publish'::text, 'change'::text]))),
    CONSTRAINT headla_schedules_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'done'::text, 'failed'::text, 'cancelled'::text])))
);


--
-- Name: headla_schedules_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_schedules_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_schedules_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_schedules_id_seq OWNED BY headla_release_fixture.headla_schedules.id;


--
-- Name: headla_security_events; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_security_events (
    id bigint NOT NULL,
    line text NOT NULL,
    recorded timestamp with time zone DEFAULT now() NOT NULL
);


--
-- Name: headla_security_events_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.headla_security_events_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: headla_security_events_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.headla_security_events_id_seq OWNED BY headla_release_fixture.headla_security_events.id;


--
-- Name: headla_sessions; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_sessions (
    token_hash text NOT NULL,
    id text NOT NULL,
    user_id text NOT NULL,
    expires timestamp with time zone NOT NULL,
    absolute_until timestamp with time zone NOT NULL,
    persistent boolean DEFAULT true NOT NULL,
    user_agent text DEFAULT ''::text NOT NULL,
    ip_address text,
    created timestamp with time zone DEFAULT now() NOT NULL,
    last_active timestamp with time zone DEFAULT now() NOT NULL,
    previous_hash text,
    previous_until timestamp with time zone,
    token_version integer NOT NULL
);


--
-- Name: headla_settings; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_settings (
    id integer DEFAULT 1 NOT NULL,
    project_name text DEFAULT 'Headla'::text NOT NULL,
    default_language text DEFAULT 'en'::text NOT NULL,
    signin_image_url text,
    signin_image_side text DEFAULT 'right'::text NOT NULL,
    password_min_length integer DEFAULT 15 NOT NULL,
    check_breached_passwords boolean DEFAULT false NOT NULL,
    session_idle_hours integer DEFAULT 24 NOT NULL,
    session_absolute_days integer DEFAULT 30 NOT NULL,
    session_unremembered_hours integer DEFAULT 12 NOT NULL,
    smtp_host text DEFAULT ''::text NOT NULL,
    smtp_port integer DEFAULT 587 NOT NULL,
    smtp_security text DEFAULT 'starttls'::text NOT NULL,
    smtp_username text DEFAULT ''::text NOT NULL,
    smtp_password_enc text,
    mail_from text DEFAULT ''::text NOT NULL,
    revision bigint DEFAULT 0 NOT NULL,
    secret text NOT NULL,
    seeded boolean DEFAULT false NOT NULL,
    demo boolean DEFAULT false NOT NULL,
    account_lock_failures integer DEFAULT 10 NOT NULL,
    account_lock_minutes integer DEFAULT 15 NOT NULL,
    default_time_zone text,
    two_factor_offer_closed boolean DEFAULT false NOT NULL,
    keep_camera_data boolean DEFAULT false NOT NULL,
    project_id uuid DEFAULT gen_random_uuid() NOT NULL,
    CONSTRAINT headla_settings_account_lock_failures_check CHECK (((account_lock_failures >= 3) AND (account_lock_failures <= 100))),
    CONSTRAINT headla_settings_account_lock_minutes_check CHECK (((account_lock_minutes >= 1) AND (account_lock_minutes <= 1440))),
    CONSTRAINT headla_settings_default_time_zone_check CHECK (((default_time_zone IS NULL) OR (length(default_time_zone) <= 64))),
    CONSTRAINT headla_settings_id_check CHECK ((id = 1)),
    CONSTRAINT headla_settings_password_min_length_check CHECK (((password_min_length >= 15) AND (password_min_length <= 128))),
    CONSTRAINT headla_settings_session_absolute_days_check CHECK (((session_absolute_days >= 1) AND (session_absolute_days <= 365))),
    CONSTRAINT headla_settings_session_idle_hours_check CHECK (((session_idle_hours >= 1) AND (session_idle_hours <= 720))),
    CONSTRAINT headla_settings_session_unremembered_hours_check CHECK (((session_unremembered_hours >= 1) AND (session_unremembered_hours <= 168))),
    CONSTRAINT headla_settings_signin_image_side_check CHECK ((signin_image_side = ANY (ARRAY['left'::text, 'right'::text]))),
    CONSTRAINT headla_settings_smtp_port_check CHECK (((smtp_port >= 1) AND (smtp_port <= 65535))),
    CONSTRAINT headla_settings_smtp_security_check CHECK ((smtp_security = ANY (ARRAY['none'::text, 'starttls'::text, 'tls'::text])))
);


--
-- Name: headla_spent_tokens; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_spent_tokens (
    token_hash text NOT NULL,
    ended boolean NOT NULL,
    spent_at timestamp with time zone DEFAULT now() NOT NULL
);


--
-- Name: headla_user_preferences; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_user_preferences (
    user_id text NOT NULL,
    theme text DEFAULT 'system'::text NOT NULL,
    custom_theme jsonb,
    language text,
    text_size text DEFAULT 'default'::text NOT NULL,
    font text DEFAULT 'default'::text NOT NULL,
    time_zone text,
    CONSTRAINT headla_user_preferences_font_check CHECK ((font = ANY (ARRAY['default'::text, 'atkinson'::text]))),
    CONSTRAINT headla_user_preferences_language_check CHECK (((language IS NULL) OR (length(language) <= 35))),
    CONSTRAINT headla_user_preferences_text_size_check CHECK ((text_size = ANY (ARRAY['small'::text, 'default'::text, 'large'::text, 'larger'::text]))),
    CONSTRAINT headla_user_preferences_theme_check CHECK ((theme = ANY (ARRAY['system'::text, 'light'::text, 'dark'::text, 'custom'::text]))),
    CONSTRAINT headla_user_preferences_time_zone_check CHECK (((time_zone IS NULL) OR (length(time_zone) <= 64)))
);


--
-- Name: headla_user_roles; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_user_roles (
    user_id text NOT NULL,
    role_id text NOT NULL
);


--
-- Name: headla_users; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_users (
    id text NOT NULL,
    email text NOT NULL,
    first_name text DEFAULT ''::text NOT NULL,
    last_name text DEFAULT ''::text NOT NULL,
    password_hash text NOT NULL,
    status text DEFAULT 'active'::text NOT NULL,
    last_access timestamp with time zone,
    token_version integer DEFAULT 0 NOT NULL,
    totp_secret_enc text,
    totp_enabled boolean DEFAULT false NOT NULL,
    totp_last_step bigint DEFAULT 0 NOT NULL,
    email_verified boolean DEFAULT false NOT NULL,
    failed_sign_ins integer DEFAULT 0 NOT NULL,
    locked_until timestamp with time zone
);


--
-- Name: headla_webhook_deliveries; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_webhook_deliveries (
    id text NOT NULL,
    webhook_id text NOT NULL,
    delivery text NOT NULL,
    event text NOT NULL,
    collection text,
    item text,
    attempt integer NOT NULL,
    status text NOT NULL,
    http_status integer,
    error text,
    at timestamp with time zone DEFAULT now() NOT NULL,
    duration_ms bigint DEFAULT 0 NOT NULL
);


--
-- Name: headla_webhooks; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.headla_webhooks (
    id text NOT NULL,
    name text NOT NULL,
    url text NOT NULL,
    collections text[] DEFAULT '{}'::text[] NOT NULL,
    events text[] NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    secret_enc text NOT NULL,
    created timestamp with time zone DEFAULT now() NOT NULL,
    updated timestamp with time zone DEFAULT now() NOT NULL,
    created_by text
);


--
-- Name: site_settings; Type: TABLE; Schema: headla_release_fixture; Owner: -
--

CREATE TABLE headla_release_fixture.site_settings (
    id bigint NOT NULL,
    site_name text,
    tagline text,
    contact_email text,
    maintenance_mode boolean
);


--
-- Name: site_settings_id_seq; Type: SEQUENCE; Schema: headla_release_fixture; Owner: -
--

CREATE SEQUENCE headla_release_fixture.site_settings_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;


--
-- Name: site_settings_id_seq; Type: SEQUENCE OWNED BY; Schema: headla_release_fixture; Owner: -
--

ALTER SEQUENCE headla_release_fixture.site_settings_id_seq OWNED BY headla_release_fixture.site_settings.id;


--
-- Name: articles id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.articles ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.articles_id_seq'::regclass);


--
-- Name: authors id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.authors ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.authors_id_seq'::regclass);


--
-- Name: files id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.files ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.files_id_seq'::regclass);


--
-- Name: fx_authors id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_authors ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_authors_id_seq'::regclass);


--
-- Name: fx_books id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_books ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_books_id_seq'::regclass);


--
-- Name: fx_invoices id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_invoices ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_invoices_id_seq'::regclass);


--
-- Name: fx_members id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_members ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_members_id_seq'::regclass);


--
-- Name: fx_orders id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_orders ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_orders_id_seq'::regclass);


--
-- Name: fx_posts id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_posts ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_posts_id_seq'::regclass);


--
-- Name: fx_posts_fx_tags id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_posts_fx_tags ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_posts_fx_tags_id_seq'::regclass);


--
-- Name: fx_profiles id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_profiles ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_profiles_id_seq'::regclass);


--
-- Name: fx_tags id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_tags ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_tags_id_seq'::regclass);


--
-- Name: fx_types id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_types ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.fx_types_id_seq'::regclass);


--
-- Name: headla_activity id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_activity ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_activity_id_seq'::regclass);


--
-- Name: headla_aliases id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_aliases ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_aliases_id_seq'::regclass);


--
-- Name: headla_drafts version; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_drafts ALTER COLUMN version SET DEFAULT nextval('headla_release_fixture.headla_drafts_version_seq'::regclass);


--
-- Name: headla_grants id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_grants ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_grants_id_seq'::regclass);


--
-- Name: headla_identities id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_identities ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_identities_id_seq'::regclass);


--
-- Name: headla_recovery_codes id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_recovery_codes ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_recovery_codes_id_seq'::regclass);


--
-- Name: headla_relations id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_relations ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_relations_id_seq'::regclass);


--
-- Name: headla_revisions id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_revisions ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_revisions_id_seq'::regclass);


--
-- Name: headla_row_policies id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_row_policies ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_row_policies_id_seq'::regclass);


--
-- Name: headla_schedules id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_schedules ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_schedules_id_seq'::regclass);


--
-- Name: headla_security_events id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_security_events ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.headla_security_events_id_seq'::regclass);


--
-- Name: site_settings id; Type: DEFAULT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.site_settings ALTER COLUMN id SET DEFAULT nextval('headla_release_fixture.site_settings_id_seq'::regclass);


--
-- Data for Name: _sqlx_migrations; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture._sqlx_migrations VALUES (1, 'initial', '2027-01-01 07:32:55.040366+00', true, '\x27a82548ca7ee6b9449c8d865a6aeadea45d720373ab315e13da5cac44d3ff3c22026d6c809ca56a1861777021cf28ff', 145587052);


--
-- Data for Name: articles; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.articles VALUES (2, 'Modelling relations between collections', 'modelling-relations', 'published', 2, '# Modelling relations between collections

Sample body text for this **demo** article, written in *Markdown*.', 922, false, '2026-09-18 14:30:00+00', '["guide", "schema"]', '2027-01-01 07:32:55.539071+00', '2027-01-01 07:32:55.539071+00', 2);
INSERT INTO headla_release_fixture.articles VALUES (3, 'Roles, grants and row policies', 'roles-and-policies', 'draft', 2, '# Roles, grants and row policies

Sample body text for this **demo** article, written in *Markdown*.', 0, false, NULL, '["security"]', '2027-01-01 07:32:55.549322+00', '2027-01-01 07:32:55.549322+00', 3);
INSERT INTO headla_release_fixture.articles VALUES (4, 'Release notes: autumn update', 'release-notes-autumn', 'published', 3, '# Release notes: autumn update

Sample body text for this **demo** article, written in *Markdown*.', 2310, true, '2026-10-05 08:15:00+00', '["news"]', '2027-01-01 07:32:55.559079+00', '2027-01-01 07:32:55.559079+00', 4);
INSERT INTO headla_release_fixture.articles VALUES (5, 'Our old roadmap', 'old-roadmap', 'archived', 3, '# Our old roadmap

Sample body text for this **demo** article, written in *Markdown*.', 77, false, '2025-12-01 10:00:00+00', '[]', '2027-01-01 07:32:55.568106+00', '2027-01-01 07:32:55.568106+00', 5);
INSERT INTO headla_release_fixture.articles VALUES (6, 'Filtering and sorting items', 'filtering-and-sorting', 'draft', 1, '# Filtering and sorting items

Sample body text for this **demo** article, written in *Markdown*.', 0, false, NULL, '["guide", "api"]', '2027-01-01 07:32:55.577252+00', '2027-01-01 07:32:55.577252+00', 6);
INSERT INTO headla_release_fixture.articles VALUES (1, 'Kept revision', 'getting-started', 'published', 1, '# Getting started with headless content

Sample body text for this **demo** article, written in *Markdown*.', 1840, true, '2026-09-02 09:00:00+00', '["guide", "basics"]', '2027-01-01 07:32:55.518133+00', '2027-01-01 07:32:56.337154+00', 1);


--
-- Data for Name: authors; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.authors VALUES (1, 'Mara Lindqvist', 'mara@example.com', 'Writes about design systems and type.', '20542f7f-d0c9-43e0-828d-9d8ba88b4349', '2027-01-01 07:32:55.494178+00');
INSERT INTO headla_release_fixture.authors VALUES (2, 'Tomás Ferreira', 'tomas@example.com', 'Backend engineer, coffee enthusiast.', NULL, '2027-01-01 07:32:55.499466+00');
INSERT INTO headla_release_fixture.authors VALUES (3, 'Petra Rowan', 'petra@example.com', 'Covers product news and releases.', NULL, '2027-01-01 07:32:55.502389+00');


--
-- Data for Name: files; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.files VALUES (1, 'Cover 1', 'cover-1.png', 'image/png', 3983, 48, 27, '4a129e0badea38d1fe8d0f793b1656bb115fa54983ce8e5b95740373de0e4f34', NULL, '3e5868a5-6f07-42d8-a6ac-e35e94f8c9fa', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.505898+00');
INSERT INTO headla_release_fixture.files VALUES (2, 'Cover 2', 'cover-2.png', 'image/png', 3983, 48, 27, '1b3edf47fdbe16afe9e6bf1189f6b66424187181d30678583db282587c6dd503', NULL, 'af4d3094-b6ab-4c9a-9069-1a15b5e6c33f', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.531132+00');
INSERT INTO headla_release_fixture.files VALUES (3, 'Cover 3', 'cover-3.png', 'image/png', 3983, 48, 27, '633cc7a42ce5ffa6c305aa61eeb824156e957546e076a913c32a98e6946f949b', NULL, 'ceb65597-e76b-4362-855a-a67e0261fbf3', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.543408+00');
INSERT INTO headla_release_fixture.files VALUES (4, 'Cover 4', 'cover-4.png', 'image/png', 3983, 48, 27, '56058f630e2ae5b42cee4ba0740ba1dcd72ad2e885fcfaf8e30e40586accc8de', NULL, '30a8bb5c-7c2c-403a-84fb-db40bea1fb8e', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.552884+00');
INSERT INTO headla_release_fixture.files VALUES (5, 'Cover 5', 'cover-5.png', 'image/png', 3983, 48, 27, '9cfa55b2d71a7fadfb4cb66f7638f44067a081aae74877c825aa21cf37cd0b8e', NULL, '815ce8f0-e249-428f-98d4-dcb1d9c20c1b', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.562808+00');
INSERT INTO headla_release_fixture.files VALUES (6, 'Cover 6', 'cover-6.png', 'image/png', 3983, 48, 27, '63431c9f66b289c11014f1104e7782bbc78d6e1fd572bd8e5a9caed01c8e8ea3', NULL, '67a2ea02-da29-46cc-83d6-8e7c4c45f902', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.571675+00');


--
-- Data for Name: fx_authors; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_authors VALUES (1, 'Ada');


--
-- Data for Name: fx_books; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_books VALUES (1, 'Notes', 1);


--
-- Data for Name: fx_invoices; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_invoices VALUES (1, 'first', 1);


--
-- Data for Name: fx_members; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_members VALUES (1, 'Bo');


--
-- Data for Name: fx_orders; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_orders VALUES (1, 'A-1');


--
-- Data for Name: fx_posts; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_posts VALUES (1, 'Hello');


--
-- Data for Name: fx_posts_fx_tags; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_posts_fx_tags VALUES (1, 1, 1, '01a2d02a-816c-75d2-ae51-1e164ca604c7');


--
-- Data for Name: fx_profiles; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_profiles VALUES (1, 'about Bo', 1);


--
-- Data for Name: fx_tags; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_tags VALUES (1, 'news');


--
-- Data for Name: fx_types; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.fx_types VALUES (1, 'short', 'a longer text', 3, 19.99, true, '2026-11-26 09:30:00+00', '6f0c3b1e-6f0e-4c53-9b1e-2f9d3a7f0c11', '{"a": [1, 2]}');


--
-- Data for Name: headla_activity; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_activity VALUES (32, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.582876+00', 'roles', '018f0000-0000-7000-8000-00000000000a', NULL, NULL, NULL, NULL, '01a2d02a-7ea4-74b4-87cc-1794aa872d04', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (33, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.582876+00', 'roles', '018f0000-0000-7000-8000-00000000000e', NULL, NULL, NULL, NULL, '01a2d02a-7ea4-74b4-87cc-179526a6340b', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (34, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.582876+00', 'roles', '018f0000-0000-7000-8000-00000000000b', NULL, NULL, NULL, NULL, '01a2d02a-7ea4-74b4-87cc-1796e9daf0f3', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (35, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.582876+00', 'project', 'demo content', NULL, NULL, NULL, NULL, '01a2d02a-7ea4-74b4-87cc-17978748389f', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (36, 'login', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.641105+00', 'users', '40af3779-5dc8-478a-8869-ed4113126ddd', NULL, '2806e097-7d5d-4982-8746-5824fc458faf', NULL, '{"factors": "password"}', '01a2d02a-7ed9-722a-a6bd-bd229e86e355', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (37, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.679533+00', 'collections', 'fx_types', NULL, '956d02e6-c2f1-4ea9-a765-58894e9b16ad', NULL, NULL, '01a2d02a-7f05-7028-b218-7a36c0abfefa', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (38, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.722148+00', 'fx_types', '1', NULL, '88b2436f-2d9e-4103-a327-10619987b91e', NULL, '{"id": 1, "doc": {"a": [1, 2]}, "flag": true, "ident": "6f0c3b1e-6f0e-4c53-9b1e-2f9d3a7f0c11", "int_n": 3, "moment": "2026-11-26T09:30:00+00:00", "text_l": "a longer text", "text_s": "short", "float_n": "19.99"}', '01a2d02a-7f2b-77e8-a377-dd6bb424d648', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (39, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.733775+00', 'collections', 'fx_orders', NULL, '8e66881a-9fd4-459b-a37e-81367c60ce06', NULL, NULL, '01a2d02a-7f3b-7571-bed6-5f0f7baab7bc', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (40, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.770394+00', 'collections', 'fx_invoices', NULL, 'e161d5c9-7e4e-4a1e-a8d9-a7e628f21889', NULL, NULL, '01a2d02a-7f60-74d3-9aee-6060681c3dca', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (41, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.812125+00', 'collections', 'fx_authors', NULL, '84dce635-efc1-4118-8a60-a21464375137', NULL, NULL, '01a2d02a-7f8a-7268-aa1a-c0cae62c99e5', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (42, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.854237+00', 'collections', 'fx_books', NULL, '898c5257-6480-4177-9747-733b5806b382', NULL, NULL, '01a2d02a-7fb4-758a-95c9-6d8984f06d64', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (43, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.896058+00', 'collections', 'fx_posts', NULL, '3fd6407f-190a-4009-8bf3-d65dad4acfba', NULL, NULL, '01a2d02a-7fde-76b0-af54-cb1df6ec0383', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (44, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.939638+00', 'collections', 'fx_tags', NULL, '15fc96df-7788-4565-af6a-a6c99422a81e', NULL, NULL, '01a2d02a-800a-76b5-b6c0-7b7191a00985', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (45, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.984428+00', 'collections', 'fx_members', NULL, 'ec6c487d-2c5c-4fa1-9387-1c2acf816355', NULL, NULL, '01a2d02a-8036-72df-afa5-f0631f439101', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (46, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.028644+00', 'collections', 'fx_profiles', NULL, 'ed8ba604-2e70-4932-b0e6-f4489ccacd5c', NULL, NULL, '01a2d02a-8062-73f9-aba0-0126fda7f502', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (47, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.075313+00', 'relations', 'fx_invoices.order', NULL, '1c2f38e3-5056-4b30-b901-3b5544b8d0ad', NULL, NULL, '01a2d02a-808e-7360-aeb1-0be31fa52611', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (48, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.120921+00', 'relations', 'fx_books.author', NULL, '9af413f6-689e-4806-b696-3447055a0d58', NULL, NULL, '01a2d02a-80ba-74d5-ad0e-69618b856e93', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (49, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.157267+00', 'relations', 'fx_posts_fx_tags', NULL, '0b224609-d8eb-40af-988d-3f247f36b6fd', NULL, NULL, '01a2d02a-80e2-762b-8d41-9f60b8b3b7de', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (50, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.198638+00', 'relations', 'fx_profiles.member', NULL, 'e1dfe392-7b4f-45b2-b7d5-86f4f1596792', NULL, NULL, '01a2d02a-8108-7161-88fa-0b21d46292a6', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (51, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.239072+00', 'fx_orders', '1', NULL, '1bf2656b-db42-4550-b06f-d61274b6a8ff', NULL, '{"id": 1, "number": "A-1"}', '01a2d02a-8131-75a8-96fa-e8ec62ab8de5', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (52, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.263614+00', 'fx_invoices', '1', NULL, 'c2f75987-d071-4d2d-a21f-daf3709b8875', NULL, '{"id": 1, "label": "first", "order": 1}', '01a2d02a-8148-77f8-abb3-0a0e2518e2b6', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (53, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.281369+00', 'fx_authors', '1', NULL, 'ea340ec9-e97f-489e-a202-00a6356ca73b', NULL, '{"id": 1, "name": "Ada"}', '01a2d02a-815a-725a-8ac0-d9c04435f518', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (54, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.281369+00', 'fx_books', '1', NULL, 'ea340ec9-e97f-489e-a202-00a6356ca73b', NULL, '{"id": 1, "title": "Notes", "author": 1}', '01a2d02a-815c-75e6-ad39-ea2a8fbf184f', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (55, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.300143+00', 'fx_posts', '1', NULL, '0e688d88-c560-4d28-bbcb-a9032fe0d93c', NULL, '{"id": 1, "title": "Hello"}', '01a2d02a-816d-76e4-aadc-c16cf698de2f', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (56, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.300143+00', 'fx_tags', '1', NULL, '0e688d88-c560-4d28-bbcb-a9032fe0d93c', NULL, '{"id": 1, "name": "news"}', '01a2d02a-816e-735f-907b-a3b19371a364', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (57, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.300143+00', 'fx_posts_fx_tags', '1', NULL, '0e688d88-c560-4d28-bbcb-a9032fe0d93c', NULL, '{"id": 1, "fx_tags_id": 1, "link_order": "01a2d02a-816c-75d2-ae51-1e164ca604c7", "fx_posts_id": 1}', '01a2d02a-816f-7510-96b3-1f8c9d27c56d', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (58, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.319276+00', 'fx_members', '1', NULL, 'f1244435-f913-438c-97d5-2134feb1a41e', NULL, '{"id": 1, "name": "Bo"}', '01a2d02a-8180-738b-85b7-d4a875a9a349', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (59, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.319276+00', 'fx_profiles', '1', NULL, 'f1244435-f913-438c-97d5-2134feb1a41e', NULL, '{"id": 1, "bio": "about Bo", "member": 1}', '01a2d02a-8181-729b-836e-4c2ea9e7aa07', NULL);
INSERT INTO headla_release_fixture.headla_activity VALUES (60, 'update', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.337154+00', 'articles', '1', NULL, '729af8ee-21a7-4d63-b517-38e8d6850aa1', '{"title": "Getting started with headless content", "date_updated": "2027-01-01T07:32:55.518133+00:00"}', '{"title": "Kept revision", "date_updated": "2027-01-01T07:32:56.337154+00:00"}', '01a2d02a-8192-7059-b002-25ec3073fe97', NULL);


--
-- Data for Name: headla_aliases; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_auth_providers; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_collections; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_collections VALUES ('articles', 'file-text', '#1971C2', 'Blog posts and news', false, 'title', 1, NULL, NULL, 'Article', 'Articles', 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('authors', 'users', '#6741D9', 'People who write articles', false, 'name', 2, NULL, NULL, 'Author', 'Authors', 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('site_settings', 'globe', '#E8590C', 'Global settings for the website', true, NULL, 3, 'Site settings', NULL, 'Setting', 'Settings', 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('files', 'image', '#0C8599', 'Uploaded files: pictures, documents and more', false, 'title', 4, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_types', 'folder', '', '', false, NULL, 5, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_orders', 'folder', '', '', false, NULL, 6, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_invoices', 'folder', '', '', false, NULL, 7, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_authors', 'folder', '', '', false, NULL, 8, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_books', 'folder', '', '', false, NULL, 9, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_posts', 'folder', '', '', false, NULL, 10, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_tags', 'folder', '', '', false, NULL, 11, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_members', 'folder', '', '', false, NULL, 12, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_profiles', 'folder', '', '', false, NULL, 13, NULL, NULL, NULL, NULL, 'number', 'simple');
INSERT INTO headla_release_fixture.headla_collections VALUES ('fx_posts_fx_tags', 'link', '', 'Links fx_posts and fx_tags.', false, NULL, 14, NULL, NULL, NULL, NULL, 'number', 'simple');


--
-- Data for Name: headla_drafts; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_drafts VALUES ('articles', NULL, '{"title": "Kept draft"}', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.359477+00', '1', '{}', 1, NULL);


--
-- Data for Name: headla_export_offsets; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_fields; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'title', 'string', false, false, false, false, NULL, '[]', NULL, 'What the library shows', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'filename', 'string', true, false, false, false, NULL, '[]', NULL, 'The name a download is saved under', 2, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'type', 'string', false, true, false, false, NULL, '[]', NULL, 'What kind of file it is, read from its content', 3, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'size', 'integer', false, true, false, false, NULL, '[]', NULL, 'Bytes', 4, NULL, '{"max": null, "min": null, "step": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'width', 'integer', false, true, false, false, NULL, '[]', NULL, 'Pixels, for a picture', 5, NULL, '{"max": null, "min": null, "step": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'height', 'integer', false, true, false, false, NULL, '[]', NULL, 'Pixels, for a picture', 6, NULL, '{"max": null, "min": null, "step": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'checksum', 'string', false, true, false, false, NULL, '[]', NULL, 'SHA-256 of the bytes', 7, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'description', 'text', false, false, false, false, NULL, '[]', NULL, '', 8, NULL, '{"rows": 6, "max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'storage', 'uuid', false, true, true, false, NULL, '[]', 'uuid', 'Where the file is stored', 9, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'uploaded_by', 'string', false, true, false, false, NULL, '[]', 'user-created', 'Who uploaded it', 10, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('files', 'date_created', 'dateTime', false, true, false, false, NULL, '[]', 'date-created', '', 11, NULL, '{"max": null, "min": null, "step": null, "set_when_field": null, "set_when_value": null}', 'relative-date', '{"date_after_days": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('authors', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('authors', 'name', 'string', true, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('authors', 'email', 'string', false, false, false, true, NULL, '[]', NULL, '', 2, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('authors', 'bio', 'text', false, false, false, false, NULL, '[]', NULL, '', 3, NULL, '{"rows": 6, "max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('authors', 'user_id', 'uuid', false, false, true, false, NULL, '[]', NULL, 'The signed-in user who writes as this author', 4, NULL, '{"offer": "active"}', NULL, '{"show_email": false}', 'User', false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('authors', 'date_created', 'dateTime', false, true, true, false, NULL, '[]', 'date-created', '', 5, NULL, '{"max": null, "min": null, "step": null, "set_when_field": null, "set_when_value": null}', NULL, '{"style": "datetime"}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'title', 'string', true, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": "Article title"}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'slug', 'string', false, false, false, true, NULL, '[]', NULL, '', 2, 'slug', '{"follows": "title", "max_length": null, "placeholder": "made-from-the-title"}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'status', 'string', true, false, false, false, '"draft"', '["published", "draft", "archived"]', NULL, '', 3, 'dropdown', '{"colors": {"draft": "grey", "archived": "orange", "published": "green"}}', 'badge', '{"colors": {"draft": "grey", "archived": "orange", "published": "green"}}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'author', 'm2o', false, false, false, false, NULL, '[]', NULL, '', 4, NULL, '{"limit": 200, "default_to_me": true}', NULL, '{"show_id": false}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'body', 'text', false, false, false, false, NULL, '[]', NULL, '', 5, 'markdown', '{"rows": 8, "preview": true, "max_length": null, "placeholder": "Start writing the article here."}', NULL, '{"max_length": null}', NULL, true, NULL, true, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'views', 'integer', false, true, false, false, '0', '[]', NULL, '', 6, NULL, '{"max": null, "min": null, "step": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'featured', 'boolean', false, false, false, false, 'false', '[]', NULL, '', 7, NULL, '{"label_on": "Yes", "label_off": "No"}', NULL, '{"no": "No", "yes": "Yes", "display": "words"}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'published_on', 'dateTime', false, false, false, false, NULL, '[]', NULL, '', 8, NULL, '{"max": null, "min": null, "step": null, "set_when_field": "status", "set_when_value": "published"}', 'relative-date', '{"date_after_days": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'tags', 'json', false, false, false, false, NULL, '[]', NULL, '', 9, 'tags', '{"max_tags": null, "lowercase": true, "suggestions": ["guide", "news", "api"]}', NULL, '{"max_length": null}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'date_created', 'dateTime', false, true, true, false, NULL, '[]', 'date-created', '', 10, NULL, '{"max": null, "min": null, "step": null, "set_when_field": null, "set_when_value": null}', NULL, '{"style": "datetime"}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'date_updated', 'dateTime', false, true, true, false, NULL, '[]', 'date-updated', '', 11, NULL, '{"max": null, "min": null, "step": null, "set_when_field": null, "set_when_value": null}', NULL, '{"style": "datetime"}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('articles', 'cover', 'm2o', false, false, false, false, NULL, '[]', NULL, '', 12, 'image', '{"limit": 24}', NULL, '{"show_id": false}', NULL, true, NULL, false, 'full', NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('site_settings', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('site_settings', 'site_name', 'string', true, false, false, false, '"My Site"', '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('site_settings', 'tagline', 'string', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('site_settings', 'contact_email', 'string', false, false, false, false, NULL, '[]', NULL, '', 3, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('site_settings', 'maintenance_mode', 'boolean', false, false, false, false, 'false', '[]', NULL, '', 4, NULL, '{"label_on": "Yes", "label_off": "No"}', NULL, '{"no": "No", "yes": "Yes", "display": "words"}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'text_s', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'text_l', 'text', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{"rows": 6, "max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'int_n', 'integer', false, false, false, false, NULL, '[]', NULL, '', 3, NULL, '{"max": null, "min": null, "step": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'float_n', 'float', false, false, false, false, NULL, '[]', NULL, '', 4, NULL, '{"max": null, "min": null, "step": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'flag', 'boolean', false, false, false, false, NULL, '[]', NULL, '', 5, NULL, '{"label_on": "Yes", "label_off": "No"}', NULL, '{"no": "No", "yes": "Yes", "display": "words"}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'moment', 'dateTime', false, false, false, false, NULL, '[]', NULL, '', 6, NULL, '{"max": null, "min": null, "step": null, "set_when_field": null, "set_when_value": null}', NULL, '{"style": "datetime"}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'ident', 'uuid', false, false, false, false, NULL, '[]', NULL, '', 7, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_types', 'doc', 'json', false, false, false, false, NULL, '[]', NULL, '', 8, NULL, '{"rows": 10, "language": "plain", "line_numbers": true}', NULL, '{"max_length": null}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_orders', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_orders', 'number', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_invoices', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_invoices', 'label', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_authors', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_authors', 'name', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_books', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_books', 'title', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts', 'title', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_tags', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_tags', 'name', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_members', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_members', 'name', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_profiles', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_profiles', 'bio', 'string', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{"max_length": null, "placeholder": ""}', NULL, '{"max_length": null}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_invoices', 'order', 'm2o', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_books', 'author', 'm2o', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_authors', 'books', 'o2m', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts_fx_tags', 'id', 'integer', false, true, false, false, NULL, '[]', NULL, 'Primary key, assigned automatically', 0, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts_fx_tags', 'fx_posts_id', 'm2o', false, false, false, false, NULL, '[]', NULL, '', 1, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts_fx_tags', 'fx_tags_id', 'm2o', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts_fx_tags', 'link_order', 'uuid', false, true, true, false, NULL, '[]', NULL, 'The order the links were made in. Headla fills it in.', 3, NULL, '{}', NULL, '{}', NULL, false, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_posts', 'tags', 'm2m', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_profiles', 'member', 'o2o', false, false, false, true, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');
INSERT INTO headla_release_fixture.headla_fields VALUES ('fx_members', 'profile', 'o2o-inverse', false, false, false, false, NULL, '[]', NULL, '', 2, NULL, '{}', NULL, '{}', NULL, true, NULL, false, NULL, NULL, false, NULL, '[]');


--
-- Data for Name: headla_grants; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_grants VALUES (1, '018f0000-0000-7000-8000-000000000001', 'articles', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (2, '018f0000-0000-7000-8000-000000000001', 'authors', 'select', 'allow', '{id,name,bio}', NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (3, '018f0000-0000-7000-8000-000000000001', 'site_settings', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (4, '018f0000-0000-7000-8000-000000000002', 'authors', 'select', 'allow', '{id,name,bio}', NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (5, '018f0000-0000-7000-8000-000000000002', 'site_settings', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (6, '018f0000-0000-7000-8000-00000000000e', 'articles', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (7, '018f0000-0000-7000-8000-00000000000e', 'articles', 'insert', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (8, '018f0000-0000-7000-8000-00000000000e', 'articles', 'update', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (9, '018f0000-0000-7000-8000-00000000000e', 'articles', 'delete', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (10, '018f0000-0000-7000-8000-00000000000e', 'authors', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (11, '018f0000-0000-7000-8000-00000000000e', 'authors', 'insert', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (12, '018f0000-0000-7000-8000-00000000000e', 'authors', 'update', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (13, '018f0000-0000-7000-8000-00000000000e', 'authors', 'delete', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (14, '018f0000-0000-7000-8000-00000000000e', 'site_settings', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (15, '018f0000-0000-7000-8000-00000000000e', 'site_settings', 'update', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (16, '018f0000-0000-7000-8000-00000000000b', 'articles', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (17, '018f0000-0000-7000-8000-00000000000b', 'articles', 'insert', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (18, '018f0000-0000-7000-8000-00000000000b', 'articles', 'update', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (19, '018f0000-0000-7000-8000-00000000000b', 'authors', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (20, '018f0000-0000-7000-8000-00000000000e', 'files', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (21, '018f0000-0000-7000-8000-00000000000e', 'files', 'insert', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (22, '018f0000-0000-7000-8000-00000000000e', 'files', 'update', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (23, '018f0000-0000-7000-8000-00000000000e', 'files', 'delete', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (24, '018f0000-0000-7000-8000-00000000000b', 'files', 'select', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (25, '018f0000-0000-7000-8000-00000000000b', 'files', 'insert', 'allow', NULL, NULL);
INSERT INTO headla_release_fixture.headla_grants VALUES (26, '018f0000-0000-7000-8000-00000000000b', 'files', 'update', 'allow', NULL, NULL);


--
-- Data for Name: headla_identities; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_indexes; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_indexes VALUES ('fx_posts_fx_tags', 'fx_posts_fx_tags_fx_posts_id_fx_tags_id_899bb95a', '{fx_posts_id,fx_tags_id}', true);


--
-- Data for Name: headla_outbox; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_processed_messages; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_recovery_codes; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_relations; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_relations VALUES (1, 'authors', 'user_id', 'users', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (2, 'articles', 'author', 'authors', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (3, 'articles', 'cover', 'files', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (4, 'fx_invoices', 'order', 'fx_orders', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (5, 'fx_books', 'author', 'fx_authors', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (6, 'fx_authors', 'books', 'fx_books', 'SET NULL', 'author', NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (7, 'fx_posts_fx_tags', 'fx_posts_id', 'fx_posts', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (8, 'fx_posts_fx_tags', 'fx_tags_id', 'fx_tags', 'SET NULL', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (9, 'fx_posts', 'tags', 'fx_tags', 'SET NULL', 'fx_tags_id', 'fx_posts_fx_tags', 'fx_posts_id');
INSERT INTO headla_release_fixture.headla_relations VALUES (10, 'fx_profiles', 'member', 'fx_members', 'CASCADE', NULL, NULL, NULL);
INSERT INTO headla_release_fixture.headla_relations VALUES (11, 'fx_members', 'profile', 'fx_profiles', 'SET NULL', 'member', NULL, NULL);


--
-- Data for Name: headla_revisions; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_revisions VALUES (1, 'authors', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.494178+00', NULL, '{"id": 1, "bio": "Writes about design systems and type.", "name": "Mara Lindqvist", "email": "mara@example.com", "user_id": "20542f7f-d0c9-43e0-828d-9d8ba88b4349", "date_created": "2027-01-01T07:32:55.494178+00:00"}', '{}', '{"id": 1, "bio": "Writes about design systems and type.", "name": "Mara Lindqvist", "email": "mara@example.com", "user_id": "20542f7f-d0c9-43e0-828d-9d8ba88b4349", "date_created": "2027-01-01T07:32:55.494178+00:00"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (2, 'authors', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.499466+00', NULL, '{"id": 2, "bio": "Backend engineer, coffee enthusiast.", "name": "Tomás Ferreira", "email": "tomas@example.com", "user_id": null, "date_created": "2027-01-01T07:32:55.499466+00:00"}', '{}', '{"id": 2, "bio": "Backend engineer, coffee enthusiast.", "name": "Tomás Ferreira", "email": "tomas@example.com", "user_id": null, "date_created": "2027-01-01T07:32:55.499466+00:00"}', '2');
INSERT INTO headla_release_fixture.headla_revisions VALUES (3, 'authors', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.502389+00', NULL, '{"id": 3, "bio": "Covers product news and releases.", "name": "Petra Rowan", "email": "petra@example.com", "user_id": null, "date_created": "2027-01-01T07:32:55.502389+00:00"}', '{}', '{"id": 3, "bio": "Covers product news and releases.", "name": "Petra Rowan", "email": "petra@example.com", "user_id": null, "date_created": "2027-01-01T07:32:55.502389+00:00"}', '3');
INSERT INTO headla_release_fixture.headla_revisions VALUES (4, 'files', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.505898+00', NULL, '{"id": 1, "size": 3983, "type": "image/png", "title": "Cover 1", "width": 48, "height": 27, "storage": "3e5868a5-6f07-42d8-a6ac-e35e94f8c9fa", "checksum": "4a129e0badea38d1fe8d0f793b1656bb115fa54983ce8e5b95740373de0e4f34", "filename": "cover-1.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.505898+00:00"}', '{}', '{"id": 1, "size": 3983, "type": "image/png", "title": "Cover 1", "width": 48, "height": 27, "storage": "3e5868a5-6f07-42d8-a6ac-e35e94f8c9fa", "checksum": "4a129e0badea38d1fe8d0f793b1656bb115fa54983ce8e5b95740373de0e4f34", "filename": "cover-1.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.505898+00:00"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (5, 'articles', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.518133+00', NULL, '{"id": 1, "body": "# Getting started with headless content\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "getting-started", "tags": ["guide", "basics"], "cover": 1, "title": "Getting started with headless content", "views": 1840, "author": 1, "status": "published", "featured": true, "date_created": "2027-01-01T07:32:55.518133+00:00", "date_updated": "2027-01-01T07:32:55.518133+00:00", "published_on": "2026-09-02T09:00:00+00:00"}', '{}', '{"id": 1, "body": "# Getting started with headless content\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "getting-started", "tags": ["guide", "basics"], "cover": 1, "title": "Getting started with headless content", "views": 1840, "author": 1, "status": "published", "featured": true, "date_created": "2027-01-01T07:32:55.518133+00:00", "date_updated": "2027-01-01T07:32:55.518133+00:00", "published_on": "2026-09-02T09:00:00+00:00"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (6, 'files', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.531132+00', NULL, '{"id": 2, "size": 3983, "type": "image/png", "title": "Cover 2", "width": 48, "height": 27, "storage": "af4d3094-b6ab-4c9a-9069-1a15b5e6c33f", "checksum": "1b3edf47fdbe16afe9e6bf1189f6b66424187181d30678583db282587c6dd503", "filename": "cover-2.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.531132+00:00"}', '{}', '{"id": 2, "size": 3983, "type": "image/png", "title": "Cover 2", "width": 48, "height": 27, "storage": "af4d3094-b6ab-4c9a-9069-1a15b5e6c33f", "checksum": "1b3edf47fdbe16afe9e6bf1189f6b66424187181d30678583db282587c6dd503", "filename": "cover-2.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.531132+00:00"}', '2');
INSERT INTO headla_release_fixture.headla_revisions VALUES (7, 'articles', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.539071+00', NULL, '{"id": 2, "body": "# Modelling relations between collections\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "modelling-relations", "tags": ["guide", "schema"], "cover": 2, "title": "Modelling relations between collections", "views": 922, "author": 2, "status": "published", "featured": false, "date_created": "2027-01-01T07:32:55.539071+00:00", "date_updated": "2027-01-01T07:32:55.539071+00:00", "published_on": "2026-09-18T14:30:00+00:00"}', '{}', '{"id": 2, "body": "# Modelling relations between collections\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "modelling-relations", "tags": ["guide", "schema"], "cover": 2, "title": "Modelling relations between collections", "views": 922, "author": 2, "status": "published", "featured": false, "date_created": "2027-01-01T07:32:55.539071+00:00", "date_updated": "2027-01-01T07:32:55.539071+00:00", "published_on": "2026-09-18T14:30:00+00:00"}', '2');
INSERT INTO headla_release_fixture.headla_revisions VALUES (8, 'files', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.543408+00', NULL, '{"id": 3, "size": 3983, "type": "image/png", "title": "Cover 3", "width": 48, "height": 27, "storage": "ceb65597-e76b-4362-855a-a67e0261fbf3", "checksum": "633cc7a42ce5ffa6c305aa61eeb824156e957546e076a913c32a98e6946f949b", "filename": "cover-3.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.543408+00:00"}', '{}', '{"id": 3, "size": 3983, "type": "image/png", "title": "Cover 3", "width": 48, "height": 27, "storage": "ceb65597-e76b-4362-855a-a67e0261fbf3", "checksum": "633cc7a42ce5ffa6c305aa61eeb824156e957546e076a913c32a98e6946f949b", "filename": "cover-3.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.543408+00:00"}', '3');
INSERT INTO headla_release_fixture.headla_revisions VALUES (9, 'articles', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.549322+00', NULL, '{"id": 3, "body": "# Roles, grants and row policies\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "roles-and-policies", "tags": ["security"], "cover": 3, "title": "Roles, grants and row policies", "views": 0, "author": 2, "status": "draft", "featured": false, "date_created": "2027-01-01T07:32:55.549322+00:00", "date_updated": "2027-01-01T07:32:55.549322+00:00", "published_on": null}', '{}', '{"id": 3, "body": "# Roles, grants and row policies\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "roles-and-policies", "tags": ["security"], "cover": 3, "title": "Roles, grants and row policies", "views": 0, "author": 2, "status": "draft", "featured": false, "date_created": "2027-01-01T07:32:55.549322+00:00", "date_updated": "2027-01-01T07:32:55.549322+00:00", "published_on": null}', '3');
INSERT INTO headla_release_fixture.headla_revisions VALUES (10, 'files', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.552884+00', NULL, '{"id": 4, "size": 3983, "type": "image/png", "title": "Cover 4", "width": 48, "height": 27, "storage": "30a8bb5c-7c2c-403a-84fb-db40bea1fb8e", "checksum": "56058f630e2ae5b42cee4ba0740ba1dcd72ad2e885fcfaf8e30e40586accc8de", "filename": "cover-4.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.552884+00:00"}', '{}', '{"id": 4, "size": 3983, "type": "image/png", "title": "Cover 4", "width": 48, "height": 27, "storage": "30a8bb5c-7c2c-403a-84fb-db40bea1fb8e", "checksum": "56058f630e2ae5b42cee4ba0740ba1dcd72ad2e885fcfaf8e30e40586accc8de", "filename": "cover-4.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.552884+00:00"}', '4');
INSERT INTO headla_release_fixture.headla_revisions VALUES (11, 'articles', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.559079+00', NULL, '{"id": 4, "body": "# Release notes: autumn update\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "release-notes-autumn", "tags": ["news"], "cover": 4, "title": "Release notes: autumn update", "views": 2310, "author": 3, "status": "published", "featured": true, "date_created": "2027-01-01T07:32:55.559079+00:00", "date_updated": "2027-01-01T07:32:55.559079+00:00", "published_on": "2026-10-05T08:15:00+00:00"}', '{}', '{"id": 4, "body": "# Release notes: autumn update\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "release-notes-autumn", "tags": ["news"], "cover": 4, "title": "Release notes: autumn update", "views": 2310, "author": 3, "status": "published", "featured": true, "date_created": "2027-01-01T07:32:55.559079+00:00", "date_updated": "2027-01-01T07:32:55.559079+00:00", "published_on": "2026-10-05T08:15:00+00:00"}', '4');
INSERT INTO headla_release_fixture.headla_revisions VALUES (14, 'files', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.571675+00', NULL, '{"id": 6, "size": 3983, "type": "image/png", "title": "Cover 6", "width": 48, "height": 27, "storage": "67a2ea02-da29-46cc-83d6-8e7c4c45f902", "checksum": "63431c9f66b289c11014f1104e7782bbc78d6e1fd572bd8e5a9caed01c8e8ea3", "filename": "cover-6.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.571675+00:00"}', '{}', '{"id": 6, "size": 3983, "type": "image/png", "title": "Cover 6", "width": 48, "height": 27, "storage": "67a2ea02-da29-46cc-83d6-8e7c4c45f902", "checksum": "63431c9f66b289c11014f1104e7782bbc78d6e1fd572bd8e5a9caed01c8e8ea3", "filename": "cover-6.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.571675+00:00"}', '6');
INSERT INTO headla_release_fixture.headla_revisions VALUES (15, 'articles', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.577252+00', NULL, '{"id": 6, "body": "# Filtering and sorting items\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "filtering-and-sorting", "tags": ["guide", "api"], "cover": 6, "title": "Filtering and sorting items", "views": 0, "author": 1, "status": "draft", "featured": false, "date_created": "2027-01-01T07:32:55.577252+00:00", "date_updated": "2027-01-01T07:32:55.577252+00:00", "published_on": null}', '{}', '{"id": 6, "body": "# Filtering and sorting items\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "filtering-and-sorting", "tags": ["guide", "api"], "cover": 6, "title": "Filtering and sorting items", "views": 0, "author": 1, "status": "draft", "featured": false, "date_created": "2027-01-01T07:32:55.577252+00:00", "date_updated": "2027-01-01T07:32:55.577252+00:00", "published_on": null}', '6');
INSERT INTO headla_release_fixture.headla_revisions VALUES (17, 'fx_types', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.722148+00', '88b2436f-2d9e-4103-a327-10619987b91e', '{"id": 1, "doc": {"a": [1, 2]}, "flag": true, "ident": "6f0c3b1e-6f0e-4c53-9b1e-2f9d3a7f0c11", "int_n": 3, "moment": "2026-11-26T09:30:00+00:00", "text_l": "a longer text", "text_s": "short", "float_n": "19.99"}', '{}', '{"id": 1, "doc": {"a": [1, 2]}, "flag": true, "ident": "6f0c3b1e-6f0e-4c53-9b1e-2f9d3a7f0c11", "int_n": 3, "moment": "2026-11-26T09:30:00+00:00", "text_l": "a longer text", "text_s": "short", "float_n": "19.99"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (12, 'files', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:55.562808+00', NULL, '{"id": 5, "size": 3983, "type": "image/png", "title": "Cover 5", "width": 48, "height": 27, "storage": "815ce8f0-e249-428f-98d4-dcb1d9c20c1b", "checksum": "9cfa55b2d71a7fadfb4cb66f7638f44067a081aae74877c825aa21cf37cd0b8e", "filename": "cover-5.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.562808+00:00"}', '{}', '{"id": 5, "size": 3983, "type": "image/png", "title": "Cover 5", "width": 48, "height": 27, "storage": "815ce8f0-e249-428f-98d4-dcb1d9c20c1b", "checksum": "9cfa55b2d71a7fadfb4cb66f7638f44067a081aae74877c825aa21cf37cd0b8e", "filename": "cover-5.png", "description": null, "uploaded_by": "40af3779-5dc8-478a-8869-ed4113126ddd", "date_created": "2027-01-01T07:32:55.562808+00:00"}', '5');
INSERT INTO headla_release_fixture.headla_revisions VALUES (13, 'articles', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.568106+00', NULL, '{"id": 5, "body": "# Our old roadmap\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "old-roadmap", "tags": [], "cover": 5, "title": "Our old roadmap", "views": 77, "author": 3, "status": "archived", "featured": false, "date_created": "2027-01-01T07:32:55.568106+00:00", "date_updated": "2027-01-01T07:32:55.568106+00:00", "published_on": "2025-12-01T10:00:00+00:00"}', '{}', '{"id": 5, "body": "# Our old roadmap\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "old-roadmap", "tags": [], "cover": 5, "title": "Our old roadmap", "views": 77, "author": 3, "status": "archived", "featured": false, "date_created": "2027-01-01T07:32:55.568106+00:00", "date_updated": "2027-01-01T07:32:55.568106+00:00", "published_on": "2025-12-01T10:00:00+00:00"}', '5');
INSERT INTO headla_release_fixture.headla_revisions VALUES (16, 'site_settings', NULL, 1, 'create', NULL, '2027-01-01 07:32:55.581299+00', NULL, '{"id": 1, "tagline": "Notes on building with content", "site_name": "Northwind Journal", "contact_email": "hello@example.com", "maintenance_mode": false}', '{}', '{"id": 1, "tagline": "Notes on building with content", "site_name": "Northwind Journal", "contact_email": "hello@example.com", "maintenance_mode": false}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (18, 'fx_orders', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.239072+00', '1bf2656b-db42-4550-b06f-d61274b6a8ff', '{"id": 1, "number": "A-1"}', '{}', '{"id": 1, "number": "A-1"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (19, 'fx_invoices', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.263614+00', 'c2f75987-d071-4d2d-a21f-daf3709b8875', '{"id": 1, "label": "first", "order": 1}', '{}', '{"id": 1, "label": "first", "order": 1}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (20, 'fx_authors', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.281369+00', 'ea340ec9-e97f-489e-a202-00a6356ca73b', '{"id": 1, "name": "Ada"}', '{}', '{"id": 1, "name": "Ada"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (21, 'fx_books', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.281369+00', 'ea340ec9-e97f-489e-a202-00a6356ca73b', '{"id": 1, "title": "Notes", "author": 1}', '{}', '{"id": 1, "title": "Notes", "author": 1}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (22, 'fx_posts', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.300143+00', '0e688d88-c560-4d28-bbcb-a9032fe0d93c', '{"id": 1, "title": "Hello"}', '{}', '{"id": 1, "title": "Hello"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (23, 'fx_tags', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.300143+00', '0e688d88-c560-4d28-bbcb-a9032fe0d93c', '{"id": 1, "name": "news"}', '{}', '{"id": 1, "name": "news"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (24, 'fx_posts_fx_tags', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.300143+00', '0e688d88-c560-4d28-bbcb-a9032fe0d93c', '{"id": 1, "fx_tags_id": 1, "link_order": "01a2d02a-816c-75d2-ae51-1e164ca604c7", "fx_posts_id": 1}', '{}', '{"id": 1, "fx_tags_id": 1, "link_order": "01a2d02a-816c-75d2-ae51-1e164ca604c7", "fx_posts_id": 1}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (25, 'fx_members', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.319276+00', 'f1244435-f913-438c-97d5-2134feb1a41e', '{"id": 1, "name": "Bo"}', '{}', '{"id": 1, "name": "Bo"}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (26, 'fx_profiles', NULL, 1, 'create', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.319276+00', 'f1244435-f913-438c-97d5-2134feb1a41e', '{"id": 1, "bio": "about Bo", "member": 1}', '{}', '{"id": 1, "bio": "about Bo", "member": 1}', '1');
INSERT INTO headla_release_fixture.headla_revisions VALUES (27, 'articles', NULL, 2, 'update', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.337154+00', '729af8ee-21a7-4d63-b517-38e8d6850aa1', '{"id": 1, "body": "# Getting started with headless content\n\nSample body text for this **demo** article, written in *Markdown*.", "slug": "getting-started", "tags": ["guide", "basics"], "cover": 1, "title": "Kept revision", "views": 1840, "author": 1, "status": "published", "featured": true, "date_created": "2027-01-01T07:32:55.518133+00:00", "date_updated": "2027-01-01T07:32:56.337154+00:00", "published_on": "2026-09-02T09:00:00+00:00"}', '{"title": "Getting started with headless content", "date_updated": "2027-01-01T07:32:55.518133+00:00"}', '{"title": "Kept revision", "date_updated": "2027-01-01T07:32:56.337154+00:00"}', '1');


--
-- Data for Name: headla_role_policies; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_roles; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_roles VALUES ('018f0000-0000-7000-8000-000000000001', 'Anonymous', 'Visitors who are not signed in', false, false, 'anon', NULL, 'role', true, '{}');
INSERT INTO headla_release_fixture.headla_roles VALUES ('018f0000-0000-7000-8000-000000000002', 'Signed in', 'Every signed-in user', false, false, 'authenticated', NULL, 'role', true, '{}');
INSERT INTO headla_release_fixture.headla_roles VALUES ('018f0000-0000-7000-8000-00000000000a', 'Administrator', 'Full access to everything', true, false, 'administrator', NULL, 'role', true, '{}');
INSERT INTO headla_release_fixture.headla_roles VALUES ('018f0000-0000-7000-8000-00000000000e', 'Editor', 'Writes and publishes all content', false, false, 'editor', NULL, 'role', true, '{}');
INSERT INTO headla_release_fixture.headla_roles VALUES ('018f0000-0000-7000-8000-00000000000b', 'Author', 'Writes their own articles', false, false, 'author', NULL, 'role', true, '{}');


--
-- Data for Name: headla_row_policies; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_row_policies VALUES (1, '018f0000-0000-7000-8000-000000000001', 'articles', 'select', 'published only', '{"status": {"_eq": "published"}}', NULL);
INSERT INTO headla_release_fixture.headla_row_policies VALUES (2, '018f0000-0000-7000-8000-00000000000b', 'articles', 'select', 'published or own', '{"_or": [{"status": {"_eq": "published"}}, {"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}]}', NULL);
INSERT INTO headla_release_fixture.headla_row_policies VALUES (3, '018f0000-0000-7000-8000-00000000000b', 'articles', 'insert', 'own articles', NULL, '{"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}');
INSERT INTO headla_release_fixture.headla_row_policies VALUES (4, '018f0000-0000-7000-8000-00000000000b', 'articles', 'update', 'own articles', '{"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}', '{"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}');
INSERT INTO headla_release_fixture.headla_row_policies VALUES (5, '018f0000-0000-7000-8000-00000000000b', 'files', 'update', 'own files', '{"uploaded_by": {"_eq": {"_fn": "auth.uid"}}}', '{"uploaded_by": {"_eq": {"_fn": "auth.uid"}}}');
INSERT INTO headla_release_fixture.headla_row_policies VALUES (6, '018f0000-0000-7000-8000-00000000000b', 'files', 'delete', 'own files', '{"uploaded_by": {"_eq": {"_fn": "auth.uid"}}}', NULL);


--
-- Data for Name: headla_schedules; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_schedules VALUES (1, 'articles', NULL, '2030-06-01 09:00:00+00', 'change', '{"status": "archived"}', '40af3779-5dc8-478a-8869-ed4113126ddd', '2027-01-01 07:32:56.376458+00', 'pending', NULL, NULL, '1', '{}', '{}', NULL, 0);


--
-- Data for Name: headla_security_events; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_settings; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_settings VALUES (1, 'Headla Demo', 'en', NULL, 'right', 15, false, 24, 30, 12, '', 587, 'starttls', '', NULL, '', 53, '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef', true, true, 10, 15, NULL, true, false, '10b0a125-1921-419d-814b-0bd9d4363bcd');


--
-- Data for Name: headla_user_preferences; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_user_roles; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_user_roles VALUES ('40af3779-5dc8-478a-8869-ed4113126ddd', '018f0000-0000-7000-8000-00000000000a');
INSERT INTO headla_release_fixture.headla_user_roles VALUES ('f7cc6ec9-fb31-4e4c-8fe1-65a6bf2de53b', '018f0000-0000-7000-8000-00000000000e');
INSERT INTO headla_release_fixture.headla_user_roles VALUES ('20542f7f-d0c9-43e0-828d-9d8ba88b4349', '018f0000-0000-7000-8000-00000000000b');


--
-- Data for Name: headla_users; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.headla_users VALUES ('f7cc6ec9-fb31-4e4c-8fe1-65a6bf2de53b', 'editor@example.com', 'Erin', 'Editor', '$argon2id$v=19$m=19456,t=2,p=1$V5c4VhnLwAmnmjZL1U07yQ$X6rJuSg7esCUYYL/AEodJuxY5ILR5YmTqSPjPsHYuFM', 'active', NULL, 0, NULL, false, 0, false, 0, NULL);
INSERT INTO headla_release_fixture.headla_users VALUES ('20542f7f-d0c9-43e0-828d-9d8ba88b4349', 'author@example.com', 'Mara', 'Lindqvist', '$argon2id$v=19$m=19456,t=2,p=1$xU6i46+IYXqSp/AOKwsgQA$ZT692xcuOpsvRCP0+bEeOPThJ1liTA2L7mBp+JG8i2I', 'active', NULL, 0, NULL, false, 0, false, 0, NULL);
INSERT INTO headla_release_fixture.headla_users VALUES ('40af3779-5dc8-478a-8869-ed4113126ddd', 'admin@example.com', 'Admin', 'User', '$argon2id$v=19$m=19456,t=2,p=1$APeTjY4Cv1m+MFm48SXYog$mNwfDHKXZyTz96/QjK5NBhOdTYBylf+svUL4kIA4/N4', 'active', '2027-01-01 07:32:55.641105+00', 0, NULL, false, 0, false, 0, NULL);


--
-- Data for Name: headla_webhook_deliveries; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: headla_webhooks; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--



--
-- Data for Name: site_settings; Type: TABLE DATA; Schema: headla_release_fixture; Owner: -
--

INSERT INTO headla_release_fixture.site_settings VALUES (1, 'Northwind Journal', 'Notes on building with content', 'hello@example.com', false);


--
-- Name: articles_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.articles_id_seq', 6, true);


--
-- Name: authors_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.authors_id_seq', 3, true);


--
-- Name: files_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.files_id_seq', 6, true);


--
-- Name: fx_authors_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_authors_id_seq', 1, true);


--
-- Name: fx_books_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_books_id_seq', 1, true);


--
-- Name: fx_invoices_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_invoices_id_seq', 1, true);


--
-- Name: fx_members_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_members_id_seq', 1, true);


--
-- Name: fx_orders_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_orders_id_seq', 1, true);


--
-- Name: fx_posts_fx_tags_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_posts_fx_tags_id_seq', 1, true);


--
-- Name: fx_posts_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_posts_id_seq', 1, true);


--
-- Name: fx_profiles_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_profiles_id_seq', 1, true);


--
-- Name: fx_tags_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_tags_id_seq', 1, true);


--
-- Name: fx_types_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.fx_types_id_seq', 1, true);


--
-- Name: headla_activity_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_activity_id_seq', 60, true);


--
-- Name: headla_aliases_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_aliases_id_seq', 1, false);


--
-- Name: headla_drafts_version_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_drafts_version_seq', 1, true);


--
-- Name: headla_grants_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_grants_id_seq', 26, true);


--
-- Name: headla_identities_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_identities_id_seq', 1, false);


--
-- Name: headla_recovery_codes_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_recovery_codes_id_seq', 1, false);


--
-- Name: headla_relations_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_relations_id_seq', 11, true);


--
-- Name: headla_revisions_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_revisions_id_seq', 27, true);


--
-- Name: headla_row_policies_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_row_policies_id_seq', 6, true);


--
-- Name: headla_schedules_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_schedules_id_seq', 1, true);


--
-- Name: headla_security_events_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.headla_security_events_id_seq', 1, false);


--
-- Name: site_settings_id_seq; Type: SEQUENCE SET; Schema: headla_release_fixture; Owner: -
--

SELECT pg_catalog.setval('headla_release_fixture.site_settings_id_seq', 1, true);


--
-- Name: _sqlx_migrations _sqlx_migrations_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture._sqlx_migrations
    ADD CONSTRAINT _sqlx_migrations_pkey PRIMARY KEY (version);


--
-- Name: articles articles_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.articles
    ADD CONSTRAINT articles_pkey PRIMARY KEY (id);


--
-- Name: articles articles_slug_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.articles
    ADD CONSTRAINT articles_slug_key UNIQUE (slug);


--
-- Name: authors authors_email_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.authors
    ADD CONSTRAINT authors_email_key UNIQUE (email);


--
-- Name: authors authors_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.authors
    ADD CONSTRAINT authors_pkey PRIMARY KEY (id);


--
-- Name: files files_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.files
    ADD CONSTRAINT files_pkey PRIMARY KEY (id);


--
-- Name: fx_authors fx_authors_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_authors
    ADD CONSTRAINT fx_authors_pkey PRIMARY KEY (id);


--
-- Name: fx_books fx_books_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_books
    ADD CONSTRAINT fx_books_pkey PRIMARY KEY (id);


--
-- Name: fx_invoices fx_invoices_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_invoices
    ADD CONSTRAINT fx_invoices_pkey PRIMARY KEY (id);


--
-- Name: fx_members fx_members_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_members
    ADD CONSTRAINT fx_members_pkey PRIMARY KEY (id);


--
-- Name: fx_orders fx_orders_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_orders
    ADD CONSTRAINT fx_orders_pkey PRIMARY KEY (id);


--
-- Name: fx_posts_fx_tags fx_posts_fx_tags_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_posts_fx_tags
    ADD CONSTRAINT fx_posts_fx_tags_pkey PRIMARY KEY (id);


--
-- Name: fx_posts fx_posts_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_posts
    ADD CONSTRAINT fx_posts_pkey PRIMARY KEY (id);


--
-- Name: fx_profiles fx_profiles_member_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_profiles
    ADD CONSTRAINT fx_profiles_member_key UNIQUE (member);


--
-- Name: fx_profiles fx_profiles_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_profiles
    ADD CONSTRAINT fx_profiles_pkey PRIMARY KEY (id);


--
-- Name: fx_tags fx_tags_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_tags
    ADD CONSTRAINT fx_tags_pkey PRIMARY KEY (id);


--
-- Name: fx_types fx_types_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_types
    ADD CONSTRAINT fx_types_pkey PRIMARY KEY (id);


--
-- Name: headla_activity headla_activity_key_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_activity
    ADD CONSTRAINT headla_activity_key_key UNIQUE (key);


--
-- Name: headla_activity headla_activity_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_activity
    ADD CONSTRAINT headla_activity_pkey PRIMARY KEY (id);


--
-- Name: headla_aliases headla_aliases_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_aliases
    ADD CONSTRAINT headla_aliases_pkey PRIMARY KEY (id);


--
-- Name: headla_api_tokens headla_api_tokens_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_api_tokens
    ADD CONSTRAINT headla_api_tokens_pkey PRIMARY KEY (id);


--
-- Name: headla_api_tokens headla_api_tokens_token_hash_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_api_tokens
    ADD CONSTRAINT headla_api_tokens_token_hash_key UNIQUE (token_hash);


--
-- Name: headla_auth_flows headla_auth_flows_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_auth_flows
    ADD CONSTRAINT headla_auth_flows_pkey PRIMARY KEY (state_hash);


--
-- Name: headla_auth_providers headla_auth_providers_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_auth_providers
    ADD CONSTRAINT headla_auth_providers_pkey PRIMARY KEY (id);


--
-- Name: headla_collections headla_collections_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_collections
    ADD CONSTRAINT headla_collections_pkey PRIMARY KEY (collection);


--
-- Name: headla_devices headla_devices_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_devices
    ADD CONSTRAINT headla_devices_pkey PRIMARY KEY (user_id, fingerprint);


--
-- Name: headla_drafts headla_drafts_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_drafts
    ADD CONSTRAINT headla_drafts_pkey PRIMARY KEY (collection, item_key);


--
-- Name: headla_export_offsets headla_export_offsets_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_export_offsets
    ADD CONSTRAINT headla_export_offsets_pkey PRIMARY KEY (sink);


--
-- Name: headla_fields headla_fields_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_fields
    ADD CONSTRAINT headla_fields_pkey PRIMARY KEY (collection, field);


--
-- Name: headla_grants headla_grants_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_grants
    ADD CONSTRAINT headla_grants_pkey PRIMARY KEY (id);


--
-- Name: headla_grants headla_grants_role_id_collection_privilege_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_grants
    ADD CONSTRAINT headla_grants_role_id_collection_privilege_key UNIQUE (role_id, collection, privilege);


--
-- Name: headla_identities headla_identities_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_identities
    ADD CONSTRAINT headla_identities_pkey PRIMARY KEY (id);


--
-- Name: headla_identities headla_identities_provider_subject_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_identities
    ADD CONSTRAINT headla_identities_provider_subject_key UNIQUE (provider, subject);


--
-- Name: headla_indexes headla_indexes_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_indexes
    ADD CONSTRAINT headla_indexes_pkey PRIMARY KEY (collection, name);


--
-- Name: headla_one_time_tokens headla_one_time_tokens_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_one_time_tokens
    ADD CONSTRAINT headla_one_time_tokens_pkey PRIMARY KEY (token_hash);


--
-- Name: headla_outbox headla_outbox_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_outbox
    ADD CONSTRAINT headla_outbox_pkey PRIMARY KEY (id);


--
-- Name: headla_processed_messages headla_processed_messages_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_processed_messages
    ADD CONSTRAINT headla_processed_messages_pkey PRIMARY KEY (consumer, message_id);


--
-- Name: headla_recovery_codes headla_recovery_codes_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_recovery_codes
    ADD CONSTRAINT headla_recovery_codes_pkey PRIMARY KEY (id);


--
-- Name: headla_relations headla_relations_from_collection_from_field_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_relations
    ADD CONSTRAINT headla_relations_from_collection_from_field_key UNIQUE (from_collection, from_field);


--
-- Name: headla_relations headla_relations_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_relations
    ADD CONSTRAINT headla_relations_pkey PRIMARY KEY (id);


--
-- Name: headla_revisions headla_revisions_collection_item_version_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_revisions
    ADD CONSTRAINT headla_revisions_collection_item_version_key UNIQUE (collection, item, version);


--
-- Name: headla_revisions headla_revisions_item_key_version; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_revisions
    ADD CONSTRAINT headla_revisions_item_key_version UNIQUE (collection, item_key, version);


--
-- Name: headla_revisions headla_revisions_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_revisions
    ADD CONSTRAINT headla_revisions_pkey PRIMARY KEY (id);


--
-- Name: headla_role_policies headla_role_policies_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_role_policies
    ADD CONSTRAINT headla_role_policies_pkey PRIMARY KEY (role_id, policy_id);


--
-- Name: headla_roles headla_roles_key_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_roles
    ADD CONSTRAINT headla_roles_key_key UNIQUE (key);


--
-- Name: headla_roles headla_roles_name_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_roles
    ADD CONSTRAINT headla_roles_name_key UNIQUE (name);


--
-- Name: headla_roles headla_roles_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_roles
    ADD CONSTRAINT headla_roles_pkey PRIMARY KEY (id);


--
-- Name: headla_row_policies headla_row_policies_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_row_policies
    ADD CONSTRAINT headla_row_policies_pkey PRIMARY KEY (id);


--
-- Name: headla_row_policies headla_row_policies_role_id_collection_privilege_name_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_row_policies
    ADD CONSTRAINT headla_row_policies_role_id_collection_privilege_name_key UNIQUE (role_id, collection, privilege, name);


--
-- Name: headla_schedules headla_schedules_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_schedules
    ADD CONSTRAINT headla_schedules_pkey PRIMARY KEY (id);


--
-- Name: headla_security_events headla_security_events_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_security_events
    ADD CONSTRAINT headla_security_events_pkey PRIMARY KEY (id);


--
-- Name: headla_sessions headla_sessions_id_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_sessions
    ADD CONSTRAINT headla_sessions_id_key UNIQUE (id);


--
-- Name: headla_sessions headla_sessions_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_sessions
    ADD CONSTRAINT headla_sessions_pkey PRIMARY KEY (token_hash);


--
-- Name: headla_settings headla_settings_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_settings
    ADD CONSTRAINT headla_settings_pkey PRIMARY KEY (id);


--
-- Name: headla_spent_tokens headla_spent_tokens_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_spent_tokens
    ADD CONSTRAINT headla_spent_tokens_pkey PRIMARY KEY (token_hash);


--
-- Name: headla_user_preferences headla_user_preferences_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_user_preferences
    ADD CONSTRAINT headla_user_preferences_pkey PRIMARY KEY (user_id);


--
-- Name: headla_user_roles headla_user_roles_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_user_roles
    ADD CONSTRAINT headla_user_roles_pkey PRIMARY KEY (user_id, role_id);


--
-- Name: headla_users headla_users_email_key; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_users
    ADD CONSTRAINT headla_users_email_key UNIQUE (email);


--
-- Name: headla_users headla_users_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_users
    ADD CONSTRAINT headla_users_pkey PRIMARY KEY (id);


--
-- Name: headla_webhook_deliveries headla_webhook_deliveries_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_webhook_deliveries
    ADD CONSTRAINT headla_webhook_deliveries_pkey PRIMARY KEY (id);


--
-- Name: headla_webhooks headla_webhooks_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_webhooks
    ADD CONSTRAINT headla_webhooks_pkey PRIMARY KEY (id);


--
-- Name: site_settings site_settings_pkey; Type: CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.site_settings
    ADD CONSTRAINT site_settings_pkey PRIMARY KEY (id);


--
-- Name: fx_posts_fx_tags_fx_posts_id_fx_tags_id_899bb95a; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE UNIQUE INDEX fx_posts_fx_tags_fx_posts_id_fx_tags_id_899bb95a ON headla_release_fixture.fx_posts_fx_tags USING btree (fx_posts_id NULLS FIRST, fx_tags_id NULLS FIRST);


--
-- Name: headla_activity_item; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_activity_item ON headla_release_fixture.headla_activity USING btree (collection, item);


--
-- Name: headla_aliases_old; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_aliases_old ON headla_release_fixture.headla_aliases USING btree (kind, old_key);


--
-- Name: headla_auth_flows_expires; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_auth_flows_expires ON headla_release_fixture.headla_auth_flows USING btree (expires);


--
-- Name: headla_fts_3f4e8976ae14; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_fts_3f4e8976ae14 ON headla_release_fixture.articles USING gin (to_tsvector('simple'::regconfig, "left"(body, 50000)));


--
-- Name: headla_identities_user; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_identities_user ON headla_release_fixture.headla_identities USING btree (user_id);


--
-- Name: headla_one_time_tokens_user; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_one_time_tokens_user ON headla_release_fixture.headla_one_time_tokens USING btree (user_id, purpose);


--
-- Name: headla_outbox_due; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_outbox_due ON headla_release_fixture.headla_outbox USING btree (kind, due, created);


--
-- Name: headla_processed_messages_processed; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_processed_messages_processed ON headla_release_fixture.headla_processed_messages USING btree (processed);


--
-- Name: headla_recovery_codes_user; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_recovery_codes_user ON headla_release_fixture.headla_recovery_codes USING btree (user_id);


--
-- Name: headla_schedules_due; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_schedules_due ON headla_release_fixture.headla_schedules USING btree (run_at) WHERE (state = 'pending'::text);


--
-- Name: headla_schedules_item; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_schedules_item ON headla_release_fixture.headla_schedules USING btree (collection, item);


--
-- Name: headla_schedules_item_key; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_schedules_item_key ON headla_release_fixture.headla_schedules USING btree (collection, item_key);


--
-- Name: headla_sessions_previous; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_sessions_previous ON headla_release_fixture.headla_sessions USING btree (previous_hash) WHERE (previous_hash IS NOT NULL);


--
-- Name: headla_sessions_user; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_sessions_user ON headla_release_fixture.headla_sessions USING btree (user_id);


--
-- Name: headla_spent_tokens_spent_at; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_spent_tokens_spent_at ON headla_release_fixture.headla_spent_tokens USING btree (spent_at);


--
-- Name: headla_trgm_132517410a90; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_132517410a90 ON headla_release_fixture.fx_books USING gin (title public.gin_trgm_ops);


--
-- Name: headla_trgm_2172a2c17b83; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_2172a2c17b83 ON headla_release_fixture.fx_invoices USING gin (label public.gin_trgm_ops);


--
-- Name: headla_trgm_23d7093c2507; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_23d7093c2507 ON headla_release_fixture.files USING gin (filename public.gin_trgm_ops);


--
-- Name: headla_trgm_263bdf9550cd; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_263bdf9550cd ON headla_release_fixture.site_settings USING gin (contact_email public.gin_trgm_ops);


--
-- Name: headla_trgm_28eb6fb8149b; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_28eb6fb8149b ON headla_release_fixture.articles USING gin (body public.gin_trgm_ops);


--
-- Name: headla_trgm_2d8c48257aed; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_2d8c48257aed ON headla_release_fixture.files USING gin (uploaded_by public.gin_trgm_ops);


--
-- Name: headla_trgm_2de8e10dc6aa; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_2de8e10dc6aa ON headla_release_fixture.articles USING gin (slug public.gin_trgm_ops);


--
-- Name: headla_trgm_343da702b787; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_343da702b787 ON headla_release_fixture.files USING gin (checksum public.gin_trgm_ops);


--
-- Name: headla_trgm_3691fca4cd78; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_3691fca4cd78 ON headla_release_fixture.files USING gin (title public.gin_trgm_ops);


--
-- Name: headla_trgm_36e76bb4eaf4; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_36e76bb4eaf4 ON headla_release_fixture.fx_authors USING gin (name public.gin_trgm_ops);


--
-- Name: headla_trgm_38e15ecc7c4c; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_38e15ecc7c4c ON headla_release_fixture.authors USING gin (email public.gin_trgm_ops);


--
-- Name: headla_trgm_59c7a934bc8d; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_59c7a934bc8d ON headla_release_fixture.fx_posts USING gin (title public.gin_trgm_ops);


--
-- Name: headla_trgm_770580e71701; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_770580e71701 ON headla_release_fixture.authors USING gin (name public.gin_trgm_ops);


--
-- Name: headla_trgm_8c09ea7843b2; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_8c09ea7843b2 ON headla_release_fixture.site_settings USING gin (tagline public.gin_trgm_ops);


--
-- Name: headla_trgm_8cb89fd602a7; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_8cb89fd602a7 ON headla_release_fixture.fx_profiles USING gin (bio public.gin_trgm_ops);


--
-- Name: headla_trgm_9d8664ed8d17; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_9d8664ed8d17 ON headla_release_fixture.articles USING gin (status public.gin_trgm_ops);


--
-- Name: headla_trgm_aadaa2dbe6f1; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_aadaa2dbe6f1 ON headla_release_fixture.files USING gin (description public.gin_trgm_ops);


--
-- Name: headla_trgm_ad123edc05ec; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_ad123edc05ec ON headla_release_fixture.site_settings USING gin (site_name public.gin_trgm_ops);


--
-- Name: headla_trgm_b19cb57f46d1; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_b19cb57f46d1 ON headla_release_fixture.articles USING gin (title public.gin_trgm_ops);


--
-- Name: headla_trgm_c25c1d1100d5; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_c25c1d1100d5 ON headla_release_fixture.fx_types USING gin (text_l public.gin_trgm_ops);


--
-- Name: headla_trgm_c8e4c3028418; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_c8e4c3028418 ON headla_release_fixture.files USING gin (type public.gin_trgm_ops);


--
-- Name: headla_trgm_df63ed1b2a2a; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_df63ed1b2a2a ON headla_release_fixture.fx_orders USING gin (number public.gin_trgm_ops);


--
-- Name: headla_trgm_e5689302d97d; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_e5689302d97d ON headla_release_fixture.fx_types USING gin (text_s public.gin_trgm_ops);


--
-- Name: headla_trgm_e86f232337f9; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_e86f232337f9 ON headla_release_fixture.fx_tags USING gin (name public.gin_trgm_ops);


--
-- Name: headla_trgm_e8e825949520; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_e8e825949520 ON headla_release_fixture.fx_members USING gin (name public.gin_trgm_ops);


--
-- Name: headla_trgm_ea1d0c892ae6; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_trgm_ea1d0c892ae6 ON headla_release_fixture.authors USING gin (bio public.gin_trgm_ops);


--
-- Name: headla_user_roles_role; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_user_roles_role ON headla_release_fixture.headla_user_roles USING btree (role_id);


--
-- Name: headla_webhook_deliveries_by_webhook; Type: INDEX; Schema: headla_release_fixture; Owner: -
--

CREATE INDEX headla_webhook_deliveries_by_webhook ON headla_release_fixture.headla_webhook_deliveries USING btree (webhook_id, at DESC);


--
-- Name: headla_activity headla_activity_append_only; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_activity_append_only BEFORE DELETE OR UPDATE ON headla_release_fixture.headla_activity FOR EACH ROW EXECUTE FUNCTION headla_release_fixture.headla_activity_append_only();


--
-- Name: headla_activity headla_activity_no_truncate; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_activity_no_truncate BEFORE TRUNCATE ON headla_release_fixture.headla_activity FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_activity_append_only();


--
-- Name: articles headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.articles REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: authors headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.authors REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: files headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.files REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_authors headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_authors REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_books headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_books REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_invoices headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_invoices REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_members headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_members REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_orders headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_orders REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_posts headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_posts REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_posts_fx_tags headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_posts_fx_tags REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_profiles headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_profiles REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_tags headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_tags REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_types headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.fx_types REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: site_settings headla_items_deleted; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_deleted AFTER DELETE ON headla_release_fixture.site_settings REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: articles headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.articles FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: authors headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.authors FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: files headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.files FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_authors headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_authors FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_books headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_books FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_invoices headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_invoices FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_members headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_members FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_orders headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_orders FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_posts headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_posts FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_posts_fx_tags headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_posts_fx_tags FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_profiles headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_profiles FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_tags headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_tags FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: fx_types headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.fx_types FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: site_settings headla_items_truncated; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_items_truncated AFTER TRUNCATE ON headla_release_fixture.site_settings FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_forget_items();


--
-- Name: headla_security_events headla_security_events_append_only; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_security_events_append_only BEFORE DELETE OR UPDATE ON headla_release_fixture.headla_security_events FOR EACH ROW EXECUTE FUNCTION headla_release_fixture.headla_security_events_append_only();


--
-- Name: headla_security_events headla_security_events_no_truncate; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_security_events_no_truncate BEFORE TRUNCATE ON headla_release_fixture.headla_security_events FOR EACH STATEMENT EXECUTE FUNCTION headla_release_fixture.headla_security_events_append_only();


--
-- Name: headla_sessions headla_sessions_spend; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_sessions_spend AFTER DELETE OR UPDATE OF token_hash, previous_hash ON headla_release_fixture.headla_sessions FOR EACH ROW EXECUTE FUNCTION headla_release_fixture.headla_spend_session_tokens();


--
-- Name: authors headla_user_links; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_user_links BEFORE INSERT OR UPDATE ON headla_release_fixture.authors FOR EACH ROW EXECUTE FUNCTION headla_release_fixture.headla_user_links_check();


--
-- Name: headla_users headla_users_clear_links; Type: TRIGGER; Schema: headla_release_fixture; Owner: -
--

CREATE TRIGGER headla_users_clear_links AFTER DELETE ON headla_release_fixture.headla_users FOR EACH ROW EXECUTE FUNCTION headla_release_fixture.headla_user_links_clear();


--
-- Name: articles articles_author_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.articles
    ADD CONSTRAINT articles_author_fkey FOREIGN KEY (author) REFERENCES headla_release_fixture.authors(id) ON DELETE SET NULL;


--
-- Name: articles articles_cover_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.articles
    ADD CONSTRAINT articles_cover_fkey FOREIGN KEY (cover) REFERENCES headla_release_fixture.files(id) ON DELETE SET NULL;


--
-- Name: fx_books fx_books_author_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_books
    ADD CONSTRAINT fx_books_author_fkey FOREIGN KEY (author) REFERENCES headla_release_fixture.fx_authors(id) ON DELETE SET NULL;


--
-- Name: fx_invoices fx_invoices_order_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_invoices
    ADD CONSTRAINT fx_invoices_order_fkey FOREIGN KEY ("order") REFERENCES headla_release_fixture.fx_orders(id) ON DELETE SET NULL;


--
-- Name: fx_posts_fx_tags fx_posts_fx_tags_fx_posts_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_posts_fx_tags
    ADD CONSTRAINT fx_posts_fx_tags_fx_posts_id_fkey FOREIGN KEY (fx_posts_id) REFERENCES headla_release_fixture.fx_posts(id) ON DELETE SET NULL;


--
-- Name: fx_posts_fx_tags fx_posts_fx_tags_fx_tags_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_posts_fx_tags
    ADD CONSTRAINT fx_posts_fx_tags_fx_tags_id_fkey FOREIGN KEY (fx_tags_id) REFERENCES headla_release_fixture.fx_tags(id) ON DELETE SET NULL;


--
-- Name: fx_profiles fx_profiles_member_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.fx_profiles
    ADD CONSTRAINT fx_profiles_member_fkey FOREIGN KEY (member) REFERENCES headla_release_fixture.fx_members(id) ON DELETE CASCADE;


--
-- Name: headla_api_tokens headla_api_tokens_role_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_api_tokens
    ADD CONSTRAINT headla_api_tokens_role_id_fkey FOREIGN KEY (role_id) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE CASCADE;


--
-- Name: headla_devices headla_devices_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_devices
    ADD CONSTRAINT headla_devices_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_drafts headla_drafts_collection_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_drafts
    ADD CONSTRAINT headla_drafts_collection_fkey FOREIGN KEY (collection) REFERENCES headla_release_fixture.headla_collections(collection) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_fields headla_fields_collection_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_fields
    ADD CONSTRAINT headla_fields_collection_fkey FOREIGN KEY (collection) REFERENCES headla_release_fixture.headla_collections(collection) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_grants headla_grants_role_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_grants
    ADD CONSTRAINT headla_grants_role_id_fkey FOREIGN KEY (role_id) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE CASCADE;


--
-- Name: headla_identities headla_identities_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_identities
    ADD CONSTRAINT headla_identities_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_indexes headla_indexes_collection_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_indexes
    ADD CONSTRAINT headla_indexes_collection_fkey FOREIGN KEY (collection) REFERENCES headla_release_fixture.headla_collections(collection) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_one_time_tokens headla_one_time_tokens_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_one_time_tokens
    ADD CONSTRAINT headla_one_time_tokens_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_recovery_codes headla_recovery_codes_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_recovery_codes
    ADD CONSTRAINT headla_recovery_codes_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_relations headla_relations_from_collection_from_field_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_relations
    ADD CONSTRAINT headla_relations_from_collection_from_field_fkey FOREIGN KEY (from_collection, from_field) REFERENCES headla_release_fixture.headla_fields(collection, field) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_revisions headla_revisions_collection_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_revisions
    ADD CONSTRAINT headla_revisions_collection_fkey FOREIGN KEY (collection) REFERENCES headla_release_fixture.headla_collections(collection) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_role_policies headla_role_policies_policy_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_role_policies
    ADD CONSTRAINT headla_role_policies_policy_id_fkey FOREIGN KEY (policy_id) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE CASCADE;


--
-- Name: headla_role_policies headla_role_policies_role_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_role_policies
    ADD CONSTRAINT headla_role_policies_role_id_fkey FOREIGN KEY (role_id) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE CASCADE;


--
-- Name: headla_roles headla_roles_based_on_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_roles
    ADD CONSTRAINT headla_roles_based_on_fkey FOREIGN KEY (based_on) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE RESTRICT;


--
-- Name: headla_row_policies headla_row_policies_collection_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_row_policies
    ADD CONSTRAINT headla_row_policies_collection_fkey FOREIGN KEY (collection) REFERENCES headla_release_fixture.headla_collections(collection) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_row_policies headla_row_policies_role_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_row_policies
    ADD CONSTRAINT headla_row_policies_role_id_fkey FOREIGN KEY (role_id) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE CASCADE;


--
-- Name: headla_schedules headla_schedules_collection_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_schedules
    ADD CONSTRAINT headla_schedules_collection_fkey FOREIGN KEY (collection) REFERENCES headla_release_fixture.headla_collections(collection) ON UPDATE CASCADE ON DELETE CASCADE;


--
-- Name: headla_sessions headla_sessions_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_sessions
    ADD CONSTRAINT headla_sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_user_preferences headla_user_preferences_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_user_preferences
    ADD CONSTRAINT headla_user_preferences_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_user_roles headla_user_roles_role_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_user_roles
    ADD CONSTRAINT headla_user_roles_role_id_fkey FOREIGN KEY (role_id) REFERENCES headla_release_fixture.headla_roles(id) ON DELETE CASCADE;


--
-- Name: headla_user_roles headla_user_roles_user_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_user_roles
    ADD CONSTRAINT headla_user_roles_user_id_fkey FOREIGN KEY (user_id) REFERENCES headla_release_fixture.headla_users(id) ON DELETE CASCADE;


--
-- Name: headla_webhook_deliveries headla_webhook_deliveries_webhook_id_fkey; Type: FK CONSTRAINT; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE ONLY headla_release_fixture.headla_webhook_deliveries
    ADD CONSTRAINT headla_webhook_deliveries_webhook_id_fkey FOREIGN KEY (webhook_id) REFERENCES headla_release_fixture.headla_webhooks(id) ON DELETE CASCADE;


--
-- Name: articles; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.articles ENABLE ROW LEVEL SECURITY;

--
-- Name: authors; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.authors ENABLE ROW LEVEL SECURITY;

--
-- Name: files; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.files ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_authors; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_authors ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_books; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_books ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_invoices; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_invoices ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_members; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_members ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_orders; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_orders ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_posts; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_posts ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_posts_fx_tags; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_posts_fx_tags ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_profiles; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_profiles ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_tags; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_tags ENABLE ROW LEVEL SECURITY;

--
-- Name: fx_types; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.fx_types ENABLE ROW LEVEL SECURITY;

--
-- Name: authors hp_delete_7_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_delete_7_0 ON headla_release_fixture.authors FOR DELETE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: files hp_delete_7_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_delete_7_0 ON headla_release_fixture.files FOR DELETE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: articles hp_delete_8_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_delete_8_0 ON headla_release_fixture.articles FOR DELETE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: files hp_insert_3_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_insert_3_0 ON headla_release_fixture.files FOR INSERT TO headla_anon, headla_authenticated WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: articles hp_insert_4_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_insert_4_0 ON headla_release_fixture.articles FOR INSERT TO headla_anon, headla_authenticated WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: files hp_insert_4_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_insert_4_0 ON headla_release_fixture.files FOR INSERT TO headla_anon, headla_authenticated WITH CHECK (('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.roles())));


--
-- Name: articles hp_insert_5_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_insert_5_0 ON headla_release_fixture.articles FOR INSERT TO headla_anon, headla_authenticated WITH CHECK ((('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.roles())) AND (author IN ( SELECT t1.id
   FROM headla_release_fixture.authors t1
  WHERE (t1.user_id = (auth.uid())::uuid)))));


--
-- Name: authors hp_insert_5_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_insert_5_0 ON headla_release_fixture.authors FOR INSERT TO headla_anon, headla_authenticated WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: articles hp_select_1_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_1_0 ON headla_release_fixture.articles FOR SELECT TO headla_anon, headla_authenticated USING ((('018f0000-0000-7000-8000-000000000001'::text = ANY (auth.read_roles())) AND (status = 'published'::text)));


--
-- Name: authors hp_select_1_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_1_0 ON headla_release_fixture.authors FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-000000000001'::text = ANY (auth.read_roles())));


--
-- Name: files hp_select_1_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_1_0 ON headla_release_fixture.files FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.read_roles())));


--
-- Name: site_settings hp_select_1_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_1_0 ON headla_release_fixture.site_settings FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-000000000001'::text = ANY (auth.read_roles())));


--
-- Name: articles hp_select_2_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_2_0 ON headla_release_fixture.articles FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.read_roles())));


--
-- Name: authors hp_select_2_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_2_0 ON headla_release_fixture.authors FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-000000000002'::text = ANY (auth.read_roles())));


--
-- Name: files hp_select_2_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_2_0 ON headla_release_fixture.files FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.read_roles())));


--
-- Name: site_settings hp_select_2_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_2_0 ON headla_release_fixture.site_settings FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-000000000002'::text = ANY (auth.read_roles())));


--
-- Name: articles hp_select_3_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_3_0 ON headla_release_fixture.articles FOR SELECT TO headla_anon, headla_authenticated USING ((('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.read_roles())) AND ((status = 'published'::text) OR (author IN ( SELECT t1.id
   FROM headla_release_fixture.authors t1
  WHERE (t1.user_id = (auth.uid())::uuid))))));


--
-- Name: authors hp_select_3_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_3_0 ON headla_release_fixture.authors FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.read_roles())));


--
-- Name: site_settings hp_select_3_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_3_0 ON headla_release_fixture.site_settings FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.read_roles())));


--
-- Name: authors hp_select_4_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_select_4_0 ON headla_release_fixture.authors FOR SELECT TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.read_roles())));


--
-- Name: site_settings hp_update_4_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_update_4_0 ON headla_release_fixture.site_settings FOR UPDATE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles()))) WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: files hp_update_5_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_update_5_0 ON headla_release_fixture.files FOR UPDATE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles()))) WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: articles hp_update_6_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_update_6_0 ON headla_release_fixture.articles FOR UPDATE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles()))) WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: authors hp_update_6_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_update_6_0 ON headla_release_fixture.authors FOR UPDATE TO headla_anon, headla_authenticated USING (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles()))) WITH CHECK (('018f0000-0000-7000-8000-00000000000e'::text = ANY (auth.roles())));


--
-- Name: files hp_update_6_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_update_6_0 ON headla_release_fixture.files FOR UPDATE TO headla_anon, headla_authenticated USING ((('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.roles())) AND (uploaded_by = auth.uid()))) WITH CHECK ((('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.roles())) AND (uploaded_by = auth.uid())));


--
-- Name: articles hp_update_7_0; Type: POLICY; Schema: headla_release_fixture; Owner: -
--

CREATE POLICY hp_update_7_0 ON headla_release_fixture.articles FOR UPDATE TO headla_anon, headla_authenticated USING ((('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.roles())) AND (author IN ( SELECT t1.id
   FROM headla_release_fixture.authors t1
  WHERE (t1.user_id = (auth.uid())::uuid))))) WITH CHECK ((('018f0000-0000-7000-8000-00000000000b'::text = ANY (auth.roles())) AND (author IN ( SELECT t1.id
   FROM headla_release_fixture.authors t1
  WHERE (t1.user_id = (auth.uid())::uuid)))));


--
-- Name: site_settings; Type: ROW SECURITY; Schema: headla_release_fixture; Owner: -
--

ALTER TABLE headla_release_fixture.site_settings ENABLE ROW LEVEL SECURITY;

--
-- PostgreSQL database dump complete
--


