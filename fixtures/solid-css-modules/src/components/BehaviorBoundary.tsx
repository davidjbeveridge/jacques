import type { ParentProps } from 'solid-js';

type BehaviorBoundaryProps = ParentProps<{
  onChildEvent: () => void;
}>;

export function BehaviorBoundary(props: BehaviorBoundaryProps) {
  return (
    <section data-jaques-slot-boundary>
      <div>{props.children}</div>
      <button data-jaques-child-action onClick={props.onChildEvent} type="button">
        Child event
      </button>
    </section>
  );
}
