import React from 'react';
import styles from './BehaviorFrame.module.css';

export function BehaviorFrame({ children, onAction }) {
  return (
    <section className={styles.frame} data-jacques-behavior-frame>
      <div>{children}</div>
      <button type="button" data-jacques-child-action onClick={onAction}>
        Child action
      </button>
    </section>
  );
}
