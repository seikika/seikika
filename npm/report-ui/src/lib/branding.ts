import { onBeforeUnmount, onMounted, shallowRef, watch, type Ref } from "vue";

const HEX = /^#[0-9a-f]{6}$/i;
const IMAGE = /^data:image\/(?:png|webp);base64,[A-Za-z0-9+/]+=*$/;
const MAX_DATA_URL = "data:image/webp;base64,".length + 4 * Math.ceil(256 * 1024 / 3);

export interface Branding {
  /** Brand color in #RRGGBB form. */
  color?: string;
  /** An embedded PNG or WebP data URL. */
  logo?: string;
}

/** A report can come from a static host or another publisher. Only render bounded raster data URLs. */
export function readBranding(value: unknown): Branding {
  if (!value || typeof value !== "object") return {};
  const { color, logo } = value as Record<string, unknown>;
  return {
    color: typeof color === "string" && HEX.test(color) ? color : undefined,
    logo: typeof logo === "string" && logo.length <= MAX_DATA_URL && IMAGE.test(logo) ? logo : undefined,
  };
}

function channels(hex: string) {
  return [1, 3, 5].map(start => Number.parseInt(hex.slice(start, start + 2), 16));
}

function luminance(rgb: number[]) {
  const [r, g, b] = rgb.map(channel => {
    const value = channel / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function accessibleMarker(color: string, ...surfaces: string[]) {
  const source = channels(color);
  const backgrounds = surfaces.map(surface => luminance(channels(surface)));
  const ratio = (rgb: number[]) => {
    const fg = luminance(rgb);
    return Math.min(...backgrounds.map(bg => (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05)));
  };
  if (ratio(source) >= 3) return color;
  const target = ratio([0, 0, 0]) > ratio([255, 255, 255]) ? 0 : 255;
  for (let step = 1; step <= 100; step++) {
    const candidate = source.map(channel => Math.round(channel + (target - channel) * step / 100));
    if (ratio(candidate) >= 3) return "#" + candidate.map(channel => channel.toString(16).padStart(2, "0")).join("");
  }
  // A custom embedding host might supply surfaces too far apart for a shared marker.
  return undefined;
}

/** Resolve the same input against the Calibration surfaces actually used by this report. */
export function useBrandingColors(root: Ref<HTMLElement | undefined>, brand: Readonly<Ref<Branding>>) {
  const colors = shallowRef<Record<string, string | undefined>>();
  let scheme: MediaQueryList | undefined;
  let observer: MutationObserver | undefined;
  function update() {
    const color = brand.value.color;
    if (!root.value || !color) {
      colors.value = undefined;
      return;
    }
    const style = getComputedStyle(root.value);
    const [ink, paper, card] = ["ink", "bg", "card"].map(surface => style.getPropertyValue(`--color-${surface}`).trim());
    colors.value = {
      "--report-brand-rule": HEX.test(ink) ? accessibleMarker(color, ink) : undefined,
      "--report-brand-marker": HEX.test(paper) && HEX.test(card) ? accessibleMarker(color, paper, card) : undefined,
    };
  }
  watch(() => brand.value.color, update, { flush: "post" });
  onMounted(() => {
    scheme = matchMedia("(prefers-color-scheme: dark)");
    scheme.addEventListener("change", update);
    observer = new MutationObserver(update);
    for (let element = root.value; element; element = element.parentElement ?? undefined) {
      observer.observe(element, { attributeFilter: ["data-theme"] });
    }
    update();
  });
  onBeforeUnmount(() => {
    observer?.disconnect();
    scheme?.removeEventListener("change", update);
  });
  return colors;
}
