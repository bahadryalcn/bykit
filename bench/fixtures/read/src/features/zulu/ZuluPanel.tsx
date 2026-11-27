import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function ZuluPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("zulu.title0")}>{t("zulu.body0")}</Card>
    <Card title={t("zulu.title1")}>{t("zulu.body1")}</Card>
    <Card title={t("zulu.title2")}>{t("zulu.body2")}</Card>
    <Card title={t("zulu.title3")}>{t("zulu.body3")}</Card>
  );
}
