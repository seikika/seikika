import { onMounted, ref, type Ref } from "vue";

/**
 * False on the first frame and true from the next, so bars and rings grow from zero when they mount
 * and read as movement rather than a jump. Reduced motion is handled by the CSS transitions.
 */
export function useGrown(): Ref<boolean> {
  const grown = ref(false);
  onMounted(() => requestAnimationFrame(() => requestAnimationFrame(() => { grown.value = true; })));
  return grown;
}
