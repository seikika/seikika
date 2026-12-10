/// <reference types="vite/client" />
import { h } from "vue";
import BrandingPreview from "./BrandingPreview.vue";
import examples from "../fixtures/branding/examples.json";
import stripe from "../fixtures/branding/stripe.png?inline";
import spotify from "../fixtures/branding/spotify.webp?inline";
import github from "../fixtures/branding/github.png?inline";

export default { title: "Design system/Brand/Customer branding" };

function example(id: keyof typeof examples, logo: string) {
  const { name, color } = examples[id];
  return { render: () => ({ setup: () => () => h(BrandingPreview, { name, color, logo }) }) };
}

export const Stripe = example("stripe", stripe);
export const Spotify = example("spotify", spotify);
export const GitHub = example("github", github);
