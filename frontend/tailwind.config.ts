import type { Config } from "tailwindcss";

const config: Config = {
  content: [
    "./src/pages/**/*.{js,ts,jsx,tsx,mdx}",
    "./src/components/**/*.{js,ts,jsx,tsx,mdx}",
    "./src/app/**/*.{js,ts,jsx,tsx,mdx}",
  ],
  theme: {
    extend: {
      colors: {
        vexora: {
          bg: "#05050A",
          card: "#0D0B18",
          border: "#251B42",
          purple: "#9333EA",
          neon: "#B84DFF",
          indigo: "#6366F1",
          silver: "#CBD5E1",
        },
      },
      boxShadow: {
        neon: "0 0 28px rgba(168, 85, 247, 0.32)",
        glass: "0 12px 40px rgba(0, 0, 0, 0.55)",
      },
      animation: {
        "pulse-slow": "pulse 4s cubic-bezier(0.4, 0, 0.6, 1) infinite",
      },
    },
  },
  plugins: [],
};

export default config;
