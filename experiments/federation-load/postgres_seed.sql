-- Bulk fixture loading. The hot records match the catalog fixture's JSON types, width and sparsity.
BEGIN;
INSERT INTO seikika.input_versions (connector, kind, records)
VALUES ('load', 'ingest', :last_row - :first_row)
RETURNING version \gset

INSERT INTO seikika.raw_records (connector, kind, external_id, data, observed_at, version)
SELECT 'load', 'service', 'service:' || slug,
    jsonb_build_object(
        'slug', slug, 'region', 'region-' || (r % 4),
        'team', 'team-' || ((r / 4) % 8), 'tier', 'tier-' || ((r / 32) % 3),
        'latency', (r * 37 % 7000) / 10.0, 'enabled', r % 7 <> 0,
        'description', 'Synthetic catalog service ' || slug
    ) || COALESCE(extra.fields, '{}'::jsonb),
    transaction_timestamp(), :version
FROM generate_series(:first_row::bigint, :last_row::bigint - 1) AS rows(r)
CROSS JOIN LATERAL (SELECT 'primary-' || lpad(r::text, greatest(8, length(r::text)), '0') AS slug) AS names
CROSS JOIN LATERAL (
    SELECT jsonb_object_agg('field' || lpad(f::text, greatest(4, length(f::text)), '0'),
        CASE f % 4
            WHEN 0 THEN to_jsonb(md5(key) || left(md5('tail:' || key), 8))
            WHEN 3 THEN to_jsonb(md5(key) || left(md5('tail:' || key), 8))
            WHEN 2 THEN to_jsonb(v % 7 <> 0)
            ELSE to_jsonb(v / 10.0)
        END) AS fields
    FROM generate_series(0, :fields - 1) AS field(f)
    CROSS JOIN LATERAL (
        SELECT :seed || ':' || slug || ':' || f AS key, (:seed + r * 101 + f * 509) % 100003 AS v
    ) AS generated
    WHERE (r + f * 3) % 10 >= 2
) AS extra;
COMMIT;
