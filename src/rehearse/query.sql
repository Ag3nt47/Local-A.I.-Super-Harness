WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5),
orders(id, who, amount, day) AS (VALUES (1, 'ann', 12.5, '2024-01-03'), (2, 'bob', 7, '2024-01-04'), (3, 'ann', NULL, '2024-02-01')),
people(who, city) AS (VALUES ('ann', 'Oslo'), ('cy', 'Rome'))
SELECT p.who || ':' || coalesce(p.city, '?') || ':' || count(o.id) || ':' || round(coalesce(sum(o.amount), 0), 1)
  || ':' || (SELECT max(i) FROM n) || ':' || CASE WHEN count(o.id) > 1 THEN 'many' ELSE 'few' END
  || ':' || coalesce(min(substr(o.day, 6, 2)), '-') || ':' || upper(substr(p.who, 1, 1)) || length(p.city)
  || ':' || (SELECT count(DISTINCT who) FROM orders WHERE amount IS NOT NULL AND who LIKE 'a%' OR who IN ('bob'))
  || ':' || row_number() OVER (ORDER BY p.who DESC)
FROM people p LEFT JOIN orders o ON o.who = p.who
GROUP BY p.who, p.city HAVING count(*) >= 1 ORDER BY 1
