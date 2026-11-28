import type { Metadata } from "next";
import "./globals.css";
import { Navbar } from "@/components/Navbar";
import { Footer } from "@/components/Footer";
import { LanguageProvider } from "@/lib/i18n";

export const metadata: Metadata = {
  title: "VEXORA — Play • Earn • Level Up • Have Fun!",
  description:
    "VEXORA Gaming Ecosystem & Public Web Dashboard powered by Nusa Studios. 21+ Mini Games, RPG Adventure, Virtual Pets, Card Gacha, Guild Wars, Tournaments & Marketplace.",
  icons: {
    icon: "/Logo_transpa.png",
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
