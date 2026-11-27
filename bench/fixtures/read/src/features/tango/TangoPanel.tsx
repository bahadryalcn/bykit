import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function TangoPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("tango.title0")}>{t("tango.body0")}</Card>
    <Card title={t("tango.title1")}>{t("tango.body1")}</Card>
    <Card title={t("tango.title2")}>{t("tango.body2")}</Card>
    <Card title={t("tango.title3")}>{t("tango.body3")}</Card>
    <Card title={t("tango.title4")}>{t("tango.body4")}</Card>
    <Card title={t("tango.title5")}>{t("tango.body5")}</Card>
  );
}
