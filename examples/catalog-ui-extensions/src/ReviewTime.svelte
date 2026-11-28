<script>
  let { iso, label, lang } = $props();
</script>

<time datetime={iso} {lang}>{label}</time>
