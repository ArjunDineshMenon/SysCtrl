import type { NextConfig } from 'next';

const rawBase = process.env.SITE_BASE_PATH || '/';
const basePath = rawBase !== '/' ? `/${rawBase.replace(/^\/+|\/+$/g, '')}` : undefined;

const nextConfig: NextConfig = {
  output: 'export',
  trailingSlash: true,
  devIndicators: false,
  basePath,
  images: { unoptimized: true },
  transpilePackages: ['@sysctrl/shared'],
  env: {
    NEXT_PUBLIC_SITE_BASE_PATH: rawBase,
    NEXT_PUBLIC_SITE_DOWNLOAD_ORIGIN: process.env.SITE_DOWNLOAD_ORIGIN || '',
  },
};

export default nextConfig;
