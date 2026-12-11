import type { Metadata } from 'next';
import { href } from '@sysctrl/shared/site';

export const DEFAULT_TITLE = 'SysCtrl — A little clarity for your computer.';
export const DEFAULT_DESCRIPTION = 'Understand what your computer is doing. A calm, local-first system monitor with readable activity, history, and alerts.';

export function siteMetadata({
  title = DEFAULT_TITLE,
  description = DEFAULT_DESCRIPTION,
  path = '',
}: {
  title?: string;
  description?: string;
  path?: string;
} = {}): Metadata {
  const siteUrl = process.env.SITE_URL;
  return {
    title,
    description,
    openGraph: {
      title,
      description,
      type: 'website',
    },
    ...(siteUrl ? { alternates: { canonical: new URL(href(path), siteUrl).toString() } } : {}),
  };
}
