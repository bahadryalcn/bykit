import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function DeltaPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("delta.title0")}>{t("delta.body0")}</Card>
    <Card title={t("delta.title1")}>{t("delta.body1")}</Card>
    <Card title={t("delta.title2")}>{t("delta.body2")}</Card>
    <Card title={t("delta.title3")}>{t("delta.body3")}</Card>
    <Card title={t("delta.title4")}>{t("delta.body4")}</Card>
    <Card title={t("delta.title5")}>{t("delta.body5")}</Card>
  );
}
