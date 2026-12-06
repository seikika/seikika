/**
 * One node in a cascade select.
 *
 * A node with `children` opens the next level. A leaf is a choice. `disabled`
 * stays in the list and is skipped by the pointer and the keyboard.
 */
export interface CascadeNode {
  /** Visible name. */
  label: string;
  /** Stable value among its siblings. */
  value: string;
  /** Shown, and not selectable. */
  disabled?: boolean;
  /** The next level. Omit it for a leaf. */
  children?: CascadeNode[];
}
