import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function LimaPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("lima.title0")}>{t("lima.body0")}</Card>
    <Card title={t("lima.title1")}>{t("lima.body1")}</Card>
    <Card title={t("lima.title2")}>{t("lima.body2")}</Card>
    <Card title={t("lima.title3")}>{t("lima.body3")}</Card>
    <Card title={t("lima.title4")}>{t("lima.body4")}</Card>
    <Card title={t("lima.title5")}>{t("lima.body5")}</Card>
  );
}
