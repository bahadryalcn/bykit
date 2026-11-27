import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function HotelPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("hotel.title0")}>{t("hotel.body0")}</Card>
    <Card title={t("hotel.title1")}>{t("hotel.body1")}</Card>
    <Card title={t("hotel.title2")}>{t("hotel.body2")}</Card>
    <Card title={t("hotel.title3")}>{t("hotel.body3")}</Card>
    <Card title={t("hotel.title4")}>{t("hotel.body4")}</Card>
    <Card title={t("hotel.title5")}>{t("hotel.body5")}</Card>
  );
}
