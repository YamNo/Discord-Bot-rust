/** @type {import('next').NextConfig} */
const nextConfig = {
  images: {
    unoptimized: true,
  },
  ...(process.env.NEXT_STANDALONE === "true" ? { output: "standalone" } : {}),
};

export default nextConfig;
