export function Rows({ itemList }: { itemList: string[] }) {
  const total = itemList.length;
  const first = itemList[0] ?? "";
  const last = itemList[itemList.length - 1] ?? "";
  return (
    <ul data-total={total} data-first={first} data-last={last}>
      {itemList.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}
