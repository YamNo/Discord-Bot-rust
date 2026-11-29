import type { Metadata } from "next";
import "./globals.css";
import { Navbar } from "@/components/Navbar";
import { Footer } from "@/components/Footer";
import { LanguageProvider } from "@/lib/i18n";

export const metadata: Metadata = {
  metadataBase: new URL(process.env.NEXT_PUBLIC_SITE_URL || "https://vxora.my.id"),
  title: "VEXORA — Play • Earn • Level Up • Have Fun!",
  description:
    "VEXORA Gaming Ecosystem & Public Web Dashboard powered by Nusa Studios. 21+ Mini Games, RPG Adventure, Virtual Pets, Card Gacha, Guild Wars, Tournaments & Marketplace.",
  openGraph: {
    title: "VEXORA — Discord Gaming Ecosystem & Web Dashboard",
    description: "Play • Earn • Level Up • Have Fun! — Powered by Nusa Studios",
    url: "https://vxora.my.id",
    siteName: "VEXORA",
    images: [{ url: "/VEXORA_Banner_Fit.png", width: 1200, height: 630, alt: "VEXORA Gaming Ecosystem" }],
    type: "website",
  },
  twitter: {
    card: "summary_large_image",
    title: "VEXORA — Play • Earn • Level Up • Have Fun!",
    description: "VEXORA Discord Gaming Bot & Public Web Dashboard by Nusa Studios",
    images: ["/VEXORA_Banner_Fit.png"],
  },
  icons: {
    icon: [
      { url: "/favicon.ico", sizes: "any" },
      { url: "/Logo_transpa.png", type: "image/png" },
    ],
    shortcut: "/favicon.ico",
    apple: "/VEXORA_Profile_Fit.png",
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" className="dark">
      <body className="flex min-h-screen flex-col antialiased selection:bg-purple-600 selection:text-white">
        <LanguageProvider>
          <Navbar />
          <main className="flex-1">{children}</main>
          <Footer />
        </LanguageProvider>
      </body>
    </html>
  );
}
