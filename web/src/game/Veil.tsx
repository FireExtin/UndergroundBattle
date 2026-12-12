import { lazy, Suspense } from 'react';

const Astrolabe = lazy(() => import('./Astrolabe'));
export const Dial = () => typeof ResizeObserver !== 'undefined' && typeof matchMedia === 'function' &&
  <Suspense fallback={null}><Astrolabe /></Suspense>;
