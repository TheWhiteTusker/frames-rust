CREATE TABLE media (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    filename    text NOT NULL,
    mime        text NOT NULL,
    size_bytes  bigint NOT NULL,
    width       int,
    height      int,
    duration_ms int,
    sha256      text NOT NULL UNIQUE,
    data        bytea NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE brands (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name          text NOT NULL,
    tagline       text NOT NULL DEFAULT '',
    logo_media_id uuid REFERENCES media(id),
    background    text NOT NULL,
    surface       text NOT NULL,
    text          text NOT NULL,
    muted         text NOT NULL,
    accent        text NOT NULL,
    accent_text   text NOT NULL,
    heading_font  text NOT NULL,
    body_font     text NOT NULL,
    radius        int  NOT NULL DEFAULT 8,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE frames (
    id                 uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name               text NOT NULL DEFAULT '',
    slug               text NOT NULL UNIQUE,
    kind               text NOT NULL CHECK (kind IN ('interactive', 'design')),
    main_type          text CHECK (main_type IN ('timeline', 'showcase')),
    brand_id           uuid REFERENCES brands(id),
    width              int NOT NULL CHECK (width BETWEEN 200 AND 7680),
    height             int NOT NULL CHECK (height BETWEEN 200 AND 7680),
    interaction        text NOT NULL DEFAULT 'touch' CHECK (interaction IN ('touch', 'auto_play', 'remote')),
    content            jsonb NOT NULL,
    schema_version     int NOT NULL DEFAULT 1,
    thumbnail_media_id uuid REFERENCES media(id),
    created_at         timestamptz NOT NULL DEFAULT now(),
    updated_at         timestamptz NOT NULL DEFAULT now(),
    deleted_at         timestamptz
);

CREATE TABLE templates (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    brand_id         uuid REFERENCES brands(id),
    name             text NOT NULL,
    kind             text NOT NULL,
    main_type        text,
    content          jsonb NOT NULL,
    preview_media_id uuid REFERENCES media(id),
    source_frame_id  uuid REFERENCES frames(id),
    created_at       timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE publications (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    frame_id     uuid NOT NULL REFERENCES frames(id),
    screen_ref   text NOT NULL,
    published_at timestamptz NOT NULL DEFAULT now(),
    removed_at   timestamptz
);
