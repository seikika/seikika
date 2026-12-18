import type { InjectionKey } from "vue";

export interface Destination {
  route: string;
  label: string;
}

// Only a host that supports report links provides this action.
export const shareView: InjectionKey<(destination: Destination) => void> = Symbol("shareView");
