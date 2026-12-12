// A yes/no question from anywhere in the code (e.g. api.ts), answered in AskHost.svelte.
// One question at a time; a second one waits until the first is answered.
export type Question = { title: string; text: string; items: string[]; yes: string; no: string };

export const current = $state<{ q: Question | null; answer: ((ok: boolean) => void) | null }>({ q: null, answer: null });
let queue: Promise<unknown> = Promise.resolve();

export function ask(q: Question): Promise<boolean> {
  const next = queue.then(
    () =>
      new Promise<boolean>((resolve) => {
        current.q = q;
        current.answer = (ok) => {
          current.q = null;
          current.answer = null;
          resolve(ok);
        };
      }),
  );
  queue = next;
  return next;
}
