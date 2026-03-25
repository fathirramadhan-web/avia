CREATE TABLE IF NOT EXISTS users (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    name text NOT NULL,
    email text NOT NULL UNIQUE,
    password text NOT NULL,
    role text NOT NULL DEFAULT 'owner',
    timezone text NOT NULL DEFAULT 'Asia/Jakarta',
    is_active boolean NOT NULL DEFAULT true,
    email_verified_at timestamptz NULL,
    remember_token text NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS ai_providers (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    slug text NOT NULL,
    name text NOT NULL,
    driver text NOT NULL,
    base_url text NULL,
    api_key_encrypted text NULL,
    is_active boolean NOT NULL,
    is_default boolean NOT NULL,
    connection_status text NOT NULL,
    last_tested_at timestamptz NULL,
    last_error text NULL,
    settings jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS ai_model_configurations (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    ai_provider_id bigint NOT NULL,
    model_id text NOT NULL,
    display_name text NOT NULL,
    task_role text NOT NULL,
    is_free boolean NOT NULL,
    is_default boolean NOT NULL,
    is_fallback boolean NOT NULL,
    context_length integer NULL,
    pricing_meta jsonb NULL,
    parameters jsonb NULL,
    is_active boolean NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS agent_configurations (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    slug text NOT NULL,
    name text NOT NULL,
    module text NOT NULL,
    role_description text NULL,
    ai_model_configuration_id bigint NULL,
    system_prompt text NULL,
    status text NOT NULL,
    is_enabled boolean NOT NULL,
    config jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS affiliate_products (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    external_product_id text NULL,
    name text NOT NULL,
    category text NOT NULL,
    seller_name text NULL,
    price numeric NULL,
    promo_price numeric NULL,
    commission_amount numeric NULL,
    commission_rate numeric NULL,
    rating numeric NULL,
    review_count integer NULL,
    sales_count integer NULL,
    stock_status text NOT NULL,
    product_url text NULL,
    affiliate_link text NULL,
    approval_status text NOT NULL,
    quality_score numeric NULL,
    metadata jsonb NULL,
    fetched_at timestamptz NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS product_research_logs (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    source text NOT NULL,
    query_term text NULL,
    category text NULL,
    status text NOT NULL,
    candidates_found integer NOT NULL,
    summary text NULL,
    metadata jsonb NULL,
    started_at timestamptz NULL,
    completed_at timestamptz NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS content_pillars (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    slug text NOT NULL,
    name text NOT NULL,
    description text NULL,
    goal text NULL,
    target_ratio_percent unsignedTinyInteger NOT NULL,
    is_active boolean NOT NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS campaigns (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    name text NOT NULL,
    slug text NOT NULL,
    objective text NULL,
    start_date date NULL,
    end_date date NULL,
    status text NOT NULL,
    target_videos_per_day unsignedTinyInteger NOT NULL,
    settings jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS content_ideas (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    content_pillar_id bigint NULL,
    affiliate_product_id bigint NULL,
    title text NOT NULL,
    angle text NULL,
    format_type text NOT NULL,
    hook_concept text NULL,
    status text NOT NULL,
    priority unsignedSmallInteger NOT NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS generated_contents (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    campaign_id bigint NULL,
    content_idea_id bigint NULL,
    affiliate_product_id bigint NULL,
    ai_model_configuration_id bigint NULL,
    title text NOT NULL,
    hook text NULL,
    script_text text NULL,
    caption text NULL,
    hashtags jsonb NULL,
    cta text NULL,
    disclosure_text text NULL,
    status text NOT NULL,
    qc_report jsonb NULL,
    approved_by bigint NULL,
    approved_at timestamptz NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS voice_profiles (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    provider_slug text NOT NULL,
    name text NOT NULL,
    language_code text NOT NULL,
    voice_id text NULL,
    gender text NULL,
    speaking_rate numeric NOT NULL,
    pitch numeric NOT NULL,
    volume_gain_db numeric NOT NULL,
    is_default boolean NOT NULL,
    is_active boolean NOT NULL,
    credentials_encrypted text NULL,
    connection_status text NOT NULL,
    last_tested_at timestamptz NULL,
    last_error text NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS media_assets (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    affiliate_product_id bigint NULL,
    generated_content_id bigint NULL,
    asset_type text NOT NULL,
    source_type text NOT NULL,
    license_status text NOT NULL,
    disk text NOT NULL,
    file_path text NOT NULL,
    mime_type text NULL,
    file_size_bytes unsignedBigInteger NULL,
    width integer NULL,
    height integer NULL,
    duration_seconds numeric NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS video_projects (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    generated_content_id bigint NULL,
    voice_profile_id bigint NULL,
    voiceover_asset_id bigint NULL,
    title text NOT NULL,
    composition_id text NOT NULL,
    aspect_ratio text NOT NULL,
    width unsignedSmallInteger NOT NULL,
    height unsignedSmallInteger NOT NULL,
    fps unsignedTinyInteger NOT NULL,
    duration_seconds numeric NULL,
    status text NOT NULL,
    qc_status text NOT NULL,
    subtitle_path text NULL,
    output_video_path text NULL,
    composition_props jsonb NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS video_render_jobs (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    video_project_id bigint NOT NULL,
    renderer text NOT NULL,
    idempotency_key text NOT NULL,
    status text NOT NULL,
    progress_percent unsignedTinyInteger NOT NULL,
    attempts unsignedSmallInteger NOT NULL,
    started_at timestamptz NULL,
    completed_at timestamptz NULL,
    error_message text NULL,
    render_metrics jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS social_accounts (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    platform text NOT NULL,
    handle text NOT NULL,
    external_account_id text NULL,
    display_name text NULL,
    avatar_url text NULL,
    status text NOT NULL,
    affiliate_status text NOT NULL,
    access_token_encrypted text NULL,
    refresh_token_encrypted text NULL,
    token_expires_at timestamptz NULL,
    scopes jsonb NULL,
    profile_stats jsonb NULL,
    last_synced_at timestamptz NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS publishing_schedules (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    video_project_id bigint NULL,
    social_account_id bigint NULL,
    platform text NOT NULL,
    scheduled_for timestamptz NOT NULL,
    timezone text NOT NULL,
    status text NOT NULL,
    idempotency_key text NOT NULL,
    external_publish_id text NULL,
    external_post_url text NULL,
    product_tag_status text NOT NULL,
    error_message text NULL,
    retry_count unsignedSmallInteger NOT NULL,
    metadata jsonb NULL,
    published_at timestamptz NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz NULL
);

CREATE TABLE IF NOT EXISTS activity_logs (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    module text NOT NULL,
    action text NOT NULL,
    level text NOT NULL,
    subject_type text NULL,
    subject_id unsignedBigInteger NULL,
    description text NOT NULL,
    context jsonb NULL,
    ip_address text NULL,
    created_at timestamptz NOT NULL
);

CREATE TABLE IF NOT EXISTS application_settings (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    group text NOT NULL,
    key text NOT NULL,
    value_text text NULL,
    value_json jsonb NULL,
    is_encrypted boolean NOT NULL,
    description text NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS video_scenes (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    video_project_id bigint NOT NULL,
    media_asset_id bigint NULL,
    scene_order unsignedSmallInteger NOT NULL,
    title text NULL,
    overlay_text text NULL,
    narration_segment text NULL,
    visual_recommendation text NULL,
    duration_seconds numeric NOT NULL,
    transition_type text NOT NULL,
    motion_effect text NOT NULL,
    highlight_keywords jsonb NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS subtitle_segments (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    video_project_id bigint NOT NULL,
    segment_order unsignedSmallInteger NOT NULL,
    start_seconds numeric NOT NULL,
    end_seconds numeric NOT NULL,
    text text NOT NULL,
    highlight_words jsonb NULL,
    timing_source text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS content_approval_logs (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id bigint NULL,
    generated_content_id bigint NULL,
    video_project_id bigint NULL,
    from_status text NULL,
    to_status text NOT NULL,
    decision text NOT NULL,
    notes text NULL,
    created_at timestamptz NOT NULL
);

CREATE TABLE IF NOT EXISTS product_categories (
    id bigint PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    parent_id bigint NULL,
    name text NOT NULL,
    slug text NOT NULL,
    theme_preset text NOT NULL,
    accent_color text NOT NULL,
    description text NULL,
    sort_order integer NOT NULL,
    is_active boolean NOT NULL,
    metadata jsonb NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

ALTER TABLE social_accounts ADD COLUMN IF NOT EXISTS refresh_token_expires_at timestamptz NULL;
ALTER TABLE social_accounts ADD COLUMN IF NOT EXISTS connected_at timestamptz NULL;
ALTER TABLE social_accounts ADD COLUMN IF NOT EXISTS disconnected_at timestamptz NULL;
ALTER TABLE social_accounts ADD COLUMN IF NOT EXISTS last_error text NULL;
ALTER TABLE social_accounts ADD COLUMN IF NOT EXISTS oauth_metadata jsonb NULL;

ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS user_id bigint NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS social_account_id bigint NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS source_platform text NOT NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS image_url text NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS analysis_result jsonb NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS analysis_score_breakdown jsonb NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS analyzed_at timestamptz NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS approved_by bigint NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS approved_at timestamptz NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS approval_notes text NULL;

ALTER TABLE campaigns ADD COLUMN IF NOT EXISTS social_account_id bigint NULL;
ALTER TABLE campaigns ADD COLUMN IF NOT EXISTS affiliate_product_id bigint NULL;

ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS category text NOT NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS target_audience text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS content_goal text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS concept_summary text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS visual_recommendation text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS cta_recommendation text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS estimated_duration_seconds unsignedSmallInteger NOT NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS needs_fact_verification boolean NOT NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS saved_to_library boolean NOT NULL;

ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS category text NOT NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS target_audience text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS narration_style text NOT NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS target_duration_seconds unsignedSmallInteger NOT NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS opening text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS main_narration text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS supporting_explanation text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS closing text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS suggested_visual_scenes jsonb NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS approval_notes text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS revision_count unsignedSmallInteger NOT NULL;

ALTER TABLE media_assets ADD COLUMN IF NOT EXISTS original_name text NULL;
ALTER TABLE media_assets ADD COLUMN IF NOT EXISTS display_order unsignedInteger NOT NULL;

ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS template_slug text NOT NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS bg_music_asset_id bigint NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS bg_music_volume numeric NOT NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS voiceover_volume numeric NOT NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS subtitle_enabled boolean NOT NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS subtitle_style jsonb NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS cta_text text NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS thumbnail_path text NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS approval_status text NOT NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS approved_by bigint NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS approved_at timestamptz NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS approval_notes text NULL;

ALTER TABLE video_render_jobs ADD COLUMN IF NOT EXISTS stage text NOT NULL;
ALTER TABLE video_render_jobs ADD COLUMN IF NOT EXISTS output_file_path text NULL;
ALTER TABLE video_render_jobs ADD COLUMN IF NOT EXISTS file_size_bytes unsignedBigInteger NULL;
ALTER TABLE video_render_jobs ADD COLUMN IF NOT EXISTS cancelled_at timestamptz NULL;

ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS product_category_id bigint NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS subcategory text NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS brand text NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS description text NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS features jsonb NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS specifications jsonb NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS target_audience text NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS research_notes text NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS data_source_type text NOT NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS verification_status text NOT NULL;
ALTER TABLE affiliate_products ADD COLUMN IF NOT EXISTS affiliate_eligibility_status text NOT NULL;

ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS product_category_id bigint NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS subcategory text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS product_name text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS content_format text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS marketing_angle text NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS experience_mode text NOT NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS experience_notes jsonb NULL;
ALTER TABLE content_ideas ADD COLUMN IF NOT EXISTS research_analysis jsonb NULL;

ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS product_category_id bigint NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS subcategory text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS content_format text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS marketing_angle text NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS experience_mode text NOT NULL;
ALTER TABLE generated_contents ADD COLUMN IF NOT EXISTS experience_notes jsonb NULL;

ALTER TABLE media_assets ADD COLUMN IF NOT EXISTS campaign_id bigint NULL;
ALTER TABLE media_assets ADD COLUMN IF NOT EXISTS product_category_id bigint NULL;
ALTER TABLE media_assets ADD COLUMN IF NOT EXISTS category_tag text NULL;

ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS product_category_id bigint NULL;
ALTER TABLE video_projects ADD COLUMN IF NOT EXISTS visual_theme_preset text NULL;

CREATE INDEX IF NOT EXISTS idx_generated_contents_status ON generated_contents(status);
CREATE INDEX IF NOT EXISTS idx_video_render_jobs_project ON video_render_jobs(video_project_id);
CREATE INDEX IF NOT EXISTS idx_activity_logs_created ON activity_logs(created_at);
CREATE INDEX IF NOT EXISTS idx_affiliate_products_status ON affiliate_products(approval_status);
