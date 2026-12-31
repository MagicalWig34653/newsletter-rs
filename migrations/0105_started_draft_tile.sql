-- Card BA80B97A: "Angefangen" became a tile of the overview. Arrangements saved before it existed get it once on
-- top; whoever removes it afterwards keeps it removed.
UPDATE overview_layouts
SET layout = JSON_ARRAY_INSERT(layout, '$[0]', JSON_OBJECT('id', 'started_draft', 'size', 'l'))
WHERE JSON_VALID(layout) AND layout NOT LIKE '%"started_draft"%';
