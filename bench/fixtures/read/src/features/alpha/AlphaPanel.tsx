import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function AlphaPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("alpha.title0")}>{t("alpha.body0")}</Card>
    <Card title={t("alpha.title1")}>{t("alpha.body1")}</Card>
    <Card title={t("alpha.title2")}>{t("alpha.body2")}</Card>
  );
}
