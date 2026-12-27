# ${{ values.name | title }}

${{ values.description }}
{% if values.tables %}
It keeps its data in PostgreSQL. The tables are in `database/schema.sql`.
{% endif %}

Test it, then start it:

```sh
node --test
node src/server.mjs
```
