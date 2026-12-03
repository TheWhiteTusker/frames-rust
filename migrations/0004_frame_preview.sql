-- A light version of a frame's content for gallery thumbnails: theme, filters, the first welcome
-- slide, and the first few items with only their title, subtitle and first picture. No item bodies,
-- no attachments, no full media lists.

CREATE FUNCTION preview_first(arr jsonb) RETURNS jsonb
LANGUAGE sql IMMUTABLE AS $$
    SELECT coalesce(
        (SELECT jsonb_agg(m) FROM (SELECT m FROM jsonb_array_elements(coalesce(arr, '[]'::jsonb)) AS m LIMIT 1) t),
        '[]'::jsonb)
$$;

CREATE FUNCTION preview_item(item jsonb) RETURNS jsonb
LANGUAGE sql IMMUTABLE AS $$
    SELECT (item - 'detail') || jsonb_build_object(
        'detail', jsonb_build_object(
            'title',    coalesce(item #> '{detail,title}', '""'::jsonb),
            'subtitle', coalesce(item #> '{detail,subtitle}', '""'::jsonb),
            'media',    preview_first(item #> '{detail,media}')))
$$;

CREATE FUNCTION preview_items(arr jsonb, max_items int) RETURNS jsonb
LANGUAGE sql IMMUTABLE AS $$
    SELECT coalesce(
        (SELECT jsonb_agg(preview_item(e) ORDER BY ord)
         FROM (SELECT e, ord FROM jsonb_array_elements(coalesce(arr, '[]'::jsonb)) WITH ORDINALITY AS t(e, ord)
               ORDER BY ord LIMIT max_items) s),
        '[]'::jsonb)
$$;

CREATE FUNCTION frame_preview(content jsonb) RETURNS jsonb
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
                    'filters', coalesce(content #> '{main,filters}', '[]'::jsonb),
                    CASE content #>> '{main,kind}' WHEN 'timeline' THEN 'events' ELSE 'items' END,
                    preview_items(
                        content #> ARRAY['main', CASE content #>> '{main,kind}' WHEN 'timeline' THEN 'events' ELSE 'items' END],
                        8)))
        ELSE '{}'::jsonb
    END
$$;
