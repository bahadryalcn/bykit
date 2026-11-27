import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function JulietPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("juliet.title0")}>{t("juliet.body0")}</Card>
    <Card title={t("juliet.title1")}>{t("juliet.body1")}</Card>
    <Card title={t("juliet.title2")}>{t("juliet.body2")}</Card>
    <Card title={t("juliet.title3")}>{t("juliet.body3")}</Card>
  );
}
