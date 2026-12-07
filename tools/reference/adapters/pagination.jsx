import { Pagination } from "@riff/component";

export default function cell(props) {
  return (
    <Pagination
      page={props.page}
      onPageChange={() => {}}
      total={props.total}
      pageSize={props.pageSize}
      pageCount={props.pageCount}
      pageSizes={props.pageSizes}
      siblings={props.siblings}
      compact={props.compact}
      disabled={props.disabled}
      style={props.width ? { width: props.width } : undefined}
    />
  );
}
