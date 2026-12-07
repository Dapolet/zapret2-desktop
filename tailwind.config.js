/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: {
          950: "#070b14",
          900: "#0b1220",
          850: "#0f192b",
          800: "#132238",
          700: "#1b304d",
          600: "#28466c",
        },
        accent: {
          300: "#7ff3e4",
          400: "#40e0d0",
          500: "#22c9bb",
          600: "#14a99e",
        },
      },
      fontFamily: {
        sans: [
          "Inter",
          "ui-sans-serif",
          "system-ui",
          "-apple-system",
          "BlinkMacSystemFont",
          "Segoe UI",
          "sans-serif",
        ],
        mono: ["SFMono-Regular", "ui-monospace", "Menlo", "Consolas", "monospace"],
      },
      boxShadow: {
        glow: "0 0 40px rgba(64, 224, 208, 0.18)",
        card: "0 10px 40px rgba(0, 0, 0, 0.35)",
      },
      keyframes: {
        pulseRing: {
          "0%, 100%": { transform: "scale(1)", opacity: "0.55" },
          "50%": { transform: "scale(1.06)", opacity: "0.9" },
        },
        fadeUp: {
          from: { opacity: "0", transform: "translateY(8px)" },
          to: { opacity: "1", transform: "translateY(0)" },
        },
      },
      animation: {
        "pulse-ring": "pulseRing 3.2s ease-in-out infinite",
        "fade-up": "fadeUp 220ms ease-out",
      },
    },
  },
  plugins: [],
};
