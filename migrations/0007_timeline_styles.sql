-- Gallery thumbnails of timelines keep the chosen style.
CREATE OR REPLACE FUNCTION frame_preview(content jsonb) RETURNS jsonb
LANGUAGE sql IMMUTABLE AS $$
    SELECT CASE
        WHEN content #>> '{main,kind}' IN ('timeline', 'showcase') THEN
            (content - 'idle' - 'main') || jsonb_build_object(
                'idle', jsonb_build_object(
                    'prompt',       coalesce(content #> '{idle,prompt}', '""'::jsonb),
                    'timeout_secs', coalesce(content #> '{idle,timeout_secs}', '60'::jsonb),
                    'slides',       preview_first(content #> '{idle,slides}')),
                'main', jsonb_build_object(
                    'kind',    content #> '{main,kind}',
                    'layout',  coalesce(content #> '{main,layout}', '"cards"'::jsonb),
                    'filters', coalesce(content #> '{main,filters}', '[]'::jsonb),
                    CASE content #>> '{main,kind}' WHEN 'timeline' THEN 'events' ELSE 'items' END,
                    preview_items(
                        content #> ARRAY['main', CASE content #>> '{main,kind}' WHEN 'timeline' THEN 'events' ELSE 'items' END],
                        8)))
        WHEN jsonb_typeof(content -> 'pages') = 'array' THEN
            (content - 'pages') || jsonb_build_object(
                'pages',
                CASE WHEN jsonb_array_length(content -> 'pages') > 0
                     THEN jsonb_build_array(content #> '{pages,0}')
                     ELSE '[]'::jsonb END)
        ELSE '{}'::jsonb
    END
$$;
