"use client"

import { PanelsTopLeft } from "lucide-react"
import { useTranslations } from "next-intl"
import { SettingsSection } from "@/components/shared/settings-section"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useIslandGap } from "@/hooks/use-appearance"
import { ISLAND_GAPS, isIslandGap } from "@/lib/island-gap"

/** The gap between the desktop workspace's islands: compact, medium or roomy. */
export function IslandGapSection() {
  const t = useTranslations("AppearanceSettings")
  const { islandGap, setIslandGap } = useIslandGap()

  // keh4l: a heading-line control like the page's other single options, so
  // it sits as one row inside the Appearance page's groups.
  return (
    <SettingsSection
      icon={PanelsTopLeft}
      title={t("islandGap.sectionTitle")}
      description={t("islandGap.sectionDescription")}
      control={
        <ToggleGroup
          type="single"
          variant="outline"
          size="sm"
          spacing={0}
          value={islandGap}
          onValueChange={(value) => {
            // Clicking the pressed item reports "" — the choice is never
            // empty, so that click keeps the current gap.
            if (isIslandGap(value)) setIslandGap(value)
          }}
          aria-label={t("islandGap.sectionTitle")}
          className="bg-background"
        >
          {ISLAND_GAPS.map((gap) => (
            <ToggleGroupItem key={gap} value={gap}>
              {t(`islandGap.options.${gap}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      }
    />
  )
}
