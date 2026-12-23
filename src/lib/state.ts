import { untrack } from "svelte";

export type Update<T> = T | ((previous: T) => T);
export type Setter<T> = (update: Update<T>) => void;
export interface Ref<T> { current: T }

// Controller updates must not subscribe the caller's effect to the old value.
export function createSetter<T>(read: () => T, write: (value: T) => void): Setter<T> {
  return update => untrack(() => write(resolveUpdate(read(), update)));
}

export function resolveUpdate<T>(previous: T, update: Update<T>): T {
  return typeof update === "function"
    ? (update as (previous: T) => T)(previous)
    : update;
}
