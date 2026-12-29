{%- for table in values.tables %}
create table ${{ table }} (id bigint generated always as identity primary key);
{%- endfor %}
